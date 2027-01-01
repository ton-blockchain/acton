use crate::{AdminOperation, AdminRequest, ImportAccountsRequest};

mod imports;
mod snapshots;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener as StdTcpListener};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use crate::contract_registry::{
    ContractRegistration, ContractRegistryStore, VerifiedSourceRegistration,
};
use crate::environment::{
    CreateEnvironmentConfig, CreateEnvironmentRequest, CreateEnvironmentSnapshotRequest,
    CreateFullTonNodeRequest, EnvironmentConfig, EnvironmentEndpoints, EnvironmentRuntime,
    EnvironmentRuntimeError, EnvironmentRuntimeFuture, EnvironmentSnapshot,
    EnvironmentSnapshotOperation, EnvironmentStatus, FullTonAccountImport, NetworkConfigUpdate,
    RemoveFullTonNodeRequest, StudioEnvironment, UpdateEnvironmentRequest,
};
use crate::environment_store::{
    LoadedEnvironments, StoredEnvironment, load_environments, persist_environment,
};
use crate::local_artifacts::{ProjectArtifactSynchronizer, ProjectFingerprint};
use crate::localnet::{self, FullLocalnet};
use rston::models::{StdAddr, StdAddrFormat};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, Notify, RwLock};
use tokio::time::{Instant, sleep, timeout};
use tracing::log;

const FIRST_LOCALNET_PORT: u16 = 5411;
const LOCALNET_READY_TIMEOUT: Duration = Duration::from_secs(15);
const LOCALNET_READY_POLL_INTERVAL: Duration = Duration::from_millis(100);
const LOCALNET_STATUS_POLL_INTERVAL: Duration = Duration::from_millis(500);
const PROJECT_ARTIFACT_POLL_INTERVAL: Duration = Duration::from_millis(750);
const PROJECT_ARTIFACT_DEBOUNCE: Duration = Duration::from_millis(500);
const PROJECT_ARTIFACT_PUBLISH_RETRY_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone)]
pub struct LocalProcessEnvironmentRuntime {
    inner: Arc<LocalProcessRuntimeInner>,
}

struct LocalProcessRuntimeInner {
    acton_executable: PathBuf,
    workspace_root: PathBuf,
    next_id: AtomicU64,
    create_lock: Mutex<()>,
    environments: RwLock<Vec<Arc<LocalEnvironment>>>,
    artifact_synchronizer: ProjectArtifactSynchronizer,
    contract_registry: ContractRegistryStore,
    persistent_artifact_targets: Vec<String>,
    artifact_coordinator_started: AtomicBool,
    artifact_coordinator_wakeup: Notify,
    shutting_down: AtomicBool,
}

struct LocalEnvironment {
    details: RwLock<StudioEnvironment>,
    driver: EnvironmentDriver,
    child: Mutex<Option<Child>>,
    lifecycle: Arc<Mutex<()>>,
    snapshot_operation: RwLock<Option<EnvironmentSnapshotOperation>>,
    generation: AtomicU64,
    resume_on_startup: AtomicBool,
    deleted: AtomicBool,
}

enum EnvironmentDriver {
    ActonSimulatedLocalnet {
        acton_executable: PathBuf,
        workspace_root: PathBuf,
        db_path: PathBuf,
        config: EnvironmentConfig,
        port: u16,
    },
    FullTonNetwork(Box<FullLocalnet>),
}

struct ArtifactRevision {
    id: u64,
    fingerprint: Option<ProjectFingerprint>,
    artifacts: Vec<VerifiedSourceRegistration>,
}

#[derive(Default)]
struct ArtifactCoordinatorState {
    next_revision: u64,
    current: Option<ArtifactRevision>,
    published_revisions: HashMap<String, (u64, u64)>,
}

impl ArtifactCoordinatorState {
    fn is_current_fingerprint(&self, fingerprint: &ProjectFingerprint) -> bool {
        self.current
            .as_ref()
            .and_then(|revision| revision.fingerprint.as_ref())
            == Some(fingerprint)
    }

    fn commit_if_stable(
        &mut self,
        before_build: ProjectFingerprint,
        after_build: &ProjectFingerprint,
        artifacts: Vec<VerifiedSourceRegistration>,
    ) -> bool {
        if before_build != *after_build {
            return false;
        }
        if self
            .current
            .as_ref()
            .is_none_or(|revision| revision.artifacts != artifacts)
        {
            self.next_revision += 1;
            self.current = Some(ArtifactRevision {
                id: self.next_revision,
                fingerprint: Some(before_build),
                artifacts,
            });
        } else if let Some(revision) = self.current.as_mut() {
            revision.fingerprint = Some(before_build);
        }
        true
    }

    fn refresh_history(&mut self, artifacts: Vec<VerifiedSourceRegistration>) {
        if self
            .current
            .as_ref()
            .is_some_and(|revision| revision.artifacts == artifacts)
        {
            return;
        }
        self.next_revision += 1;
        let fingerprint = self
            .current
            .as_ref()
            .and_then(|revision| revision.fingerprint.clone());
        self.current = Some(ArtifactRevision {
            id: self.next_revision,
            fingerprint,
            artifacts,
        });
    }

    fn needs_publish(&self, environment_id: &str, generation: u64) -> bool {
        let Some(revision) = &self.current else {
            return false;
        };
        self.published_revisions
            .get(environment_id)
            .is_none_or(|published| *published < (generation, revision.id))
    }

    fn mark_published(&mut self, environment_id: String, generation: u64, revision: u64) {
        self.published_revisions
            .insert(environment_id, (generation, revision));
    }
}

impl LocalProcessEnvironmentRuntime {
    pub async fn open(
        acton_executable: impl Into<PathBuf>,
        workspace_root: impl Into<PathBuf>,
        contract_registry: ContractRegistryStore,
        mut persistent_artifact_targets: Vec<String>,
    ) -> Result<Self, EnvironmentRuntimeError> {
        let acton_executable = acton_executable.into();
        let workspace_root = workspace_root.into();
        persistent_artifact_targets.retain(|environment_id| !environment_id.is_empty());
        persistent_artifact_targets.sort();
        persistent_artifact_targets.dedup();
        let LoadedEnvironments { records, next_id } = load_environments(&workspace_root).await?;
        let inner = Arc::new(LocalProcessRuntimeInner {
            artifact_synchronizer: ProjectArtifactSynchronizer::new(
                acton_executable.clone(),
                workspace_root.clone(),
            ),
            contract_registry,
            persistent_artifact_targets,
            acton_executable,
            workspace_root,
            next_id: AtomicU64::new(next_id),
            create_lock: Mutex::new(()),
            environments: RwLock::new(Vec::with_capacity(records.len())),
            artifact_coordinator_started: AtomicBool::new(false),
            artifact_coordinator_wakeup: Notify::new(),
            shutting_down: AtomicBool::new(false),
        });

        for record in records {
            restore_environment(&inner, record).await?;
        }
        if !inner.persistent_artifact_targets.is_empty() {
            schedule_project_artifact_sync(&inner);
        }

        Ok(Self { inner })
    }
}

impl EnvironmentRuntime for LocalProcessEnvironmentRuntime {
    fn list(&self) -> EnvironmentRuntimeFuture<'_, Vec<StudioEnvironment>> {
        Box::pin(async move {
            let environments = self.inner.environments.read().await.clone();
            let mut result = Vec::with_capacity(environments.len());
            for environment in environments {
                result.push(environment.details.read().await.clone());
            }
            Ok(result)
        })
    }

    fn create(
        &self,
        request: CreateEnvironmentRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        Box::pin(async move {
            let _create_guard = self.inner.create_lock.lock().await;
            let reserved_ports = reserved_environment_ports(&self.inner).await;
            let resolved_imported_accounts = match &request.config {
                CreateEnvironmentConfig::FullTonNetwork {
                    imported_accounts, ..
                } if !imported_accounts.is_empty() => Some(imported_accounts.clone()),
                _ => None,
            };
            let (name, config, network) =
                resolve_request(&self.inner.workspace_root, request, &reserved_ports).await?;
            let id_number = self
                .inner
                .next_id
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |next_id| {
                    next_id.checked_add(1)
                })
                .map_err(|_| EnvironmentRuntimeError::Internal {
                    code: "environment_store_id_exhausted",
                    message: "Studio cannot allocate another environment id".to_owned(),
                })?;
            let id = format!("environment-{id_number}");
            let data_dir = environment_data_dir(&self.inner.workspace_root, &id);
            tokio::fs::create_dir_all(&data_dir)
                .await
                .map_err(|error| EnvironmentRuntimeError::Internal {
                    code: "environment_storage_failed",
                    message: format!(
                        "Failed to create environment storage at {}: {error}",
                        data_dir.display()
                    ),
                })?;

            let driver = match EnvironmentDriver::new(
                &self.inner.acton_executable,
                &self.inner.workspace_root,
                &data_dir,
                &config,
                network,
            ) {
                Ok(driver) => driver,
                Err(error) => {
                    let _ = tokio::fs::remove_dir_all(&data_dir).await;
                    return Err(error);
                }
            };
            let runtime_endpoints = runtime_endpoints(&config);
            let environment = Arc::new(LocalEnvironment {
                details: RwLock::new(StudioEnvironment::new(
                    id.clone(),
                    name,
                    EnvironmentStatus::Starting,
                    config,
                    runtime_endpoints,
                )),
                driver,
                child: Mutex::new(None),
                lifecycle: Arc::new(Mutex::new(())),
                snapshot_operation: RwLock::new(None),
                generation: AtomicU64::new(1),
                resume_on_startup: AtomicBool::new(true),
                deleted: AtomicBool::new(false),
            });
            if let Err(error) =
                persist_environment_definition(&self.inner, &environment, true).await
            {
                let _ = tokio::fs::remove_dir_all(&data_dir).await;
                return Err(error);
            }
            if let Some(imported_accounts) = resolved_imported_accounts.as_deref()
                && let Err(error) = register_imported_contracts(
                    &self.inner.contract_registry,
                    &id,
                    imported_accounts,
                )
                .await
            {
                let _ = tokio::fs::remove_dir_all(&data_dir).await;
                return Err(error);
            }
            let should_monitor = match environment.driver.spawn_start() {
                Ok(child) => {
                    *environment.child.lock().await = Some(child);
                    true
                }
                Err(error) => {
                    set_environment_status(
                        &environment,
                        EnvironmentStatus::Failed,
                        Some(error.to_string()),
                    )
                    .await;
                    false
                }
            };
            let result = environment.details.read().await.clone();
            self.inner
                .environments
                .write()
                .await
                .push(Arc::clone(&environment));
            if should_monitor {
                spawn_environment_monitor(Arc::clone(&self.inner), environment, 1);
            }
            Ok(result)
        })
    }

    fn get(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            Ok(environment.details.read().await.clone())
        })
    }

    fn update(
        &self,
        environment_id: &str,
        request: UpdateEnvironmentRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let name = validate_environment_name(&request.name)?;
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _lifecycle_guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let details = environment.details.read().await.clone();
            persist_environment(
                &self.inner.workspace_root,
                &StoredEnvironment {
                    id: details.id,
                    name: name.clone(),
                    config: details.config,
                    resume_on_startup: environment.resume_on_startup.load(Ordering::Acquire),
                    network_id: network_id(&environment),
                },
            )
            .await?;
            let mut details = environment.details.write().await;
            details.name = name;
            Ok(details.clone())
        })
    }

    fn delete(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, ()> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            delete_environment_runtime(&self.inner, &environment).await?;
            Ok(())
        })
    }

    fn stop(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            stop_environment(&self.inner, &environment, true).await?;
            Ok(environment.details.read().await.clone())
        })
    }

    fn restart(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            restart_environment(&self.inner, &environment).await
        })
    }

    fn health(
        &self,
        environment_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, acton_localnet::NetworkHealth> {
        let environment_id = environment_id.to_owned();

        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;

            // Diagnostics can start an auxiliary service for a stopped network.
            // Serialize that with deletion so a read cannot recreate its storage.
            let _lifecycle_guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;

            match &environment.driver {
                EnvironmentDriver::FullTonNetwork(driver) => driver.health().await,
                EnvironmentDriver::ActonSimulatedLocalnet { .. } => {
                    Err(EnvironmentRuntimeError::Conflict {
                        code: "environment_health_unavailable",
                        message: "Health diagnostics are available for localnet environments"
                            .to_owned(),
                    })
                }
            }
        })
    }

    fn startup_state(
        &self,
        environment_id: &str,
        tail: usize,
    ) -> EnvironmentRuntimeFuture<'_, crate::EnvironmentStartupState> {
        let environment_id = environment_id.to_owned();

        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            ensure_environment_not_deleted(&environment).await?;
            full_localnet(&environment)?.startup_state(tail).await
        })
    }

    fn network_activity(
        &self,
        environment_id: &str,
        command: Option<acton_localnet::activity::ActivityCommand>,
    ) -> EnvironmentRuntimeFuture<'_, acton_localnet::activity::ActivityState> {
        use acton_localnet::activity::ActivityCommand;

        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;

            let EnvironmentDriver::FullTonNetwork(driver) = &environment.driver else {
                return Err(EnvironmentRuntimeError::Conflict {
                    code: "environment_activity_unavailable",
                    message: "Activity generation is available for localnet environments"
                        .to_owned(),
                });
            };
            let client = driver.client().await?;
            match command {
                None => client.activity().await,
                Some(ActivityCommand::Save(config)) => {
                    client.configure_activity(config, false).await
                }
                Some(ActivityCommand::Start(config)) => {
                    client.configure_activity(config, true).await
                }
                Some(ActivityCommand::Stop) => client.stop_activity().await,
            }
            .map_err(localnet::error)
        })
    }

    fn update_network_config(
        &self,
        environment_id: &str,
        request: acton_localnet::UpdateNetworkConfig,
    ) -> EnvironmentRuntimeFuture<'_, NetworkConfigUpdate> {
        let environment_id = environment_id.to_owned();

        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;

            match &environment.driver {
                EnvironmentDriver::FullTonNetwork(driver) => driver
                    .client()
                    .await?
                    .update_network_config(&request)
                    .await
                    .map(|operation| NetworkConfigUpdate::Pending {
                        operation: Box::new(operation),
                    })
                    .map_err(localnet::error),
                EnvironmentDriver::ActonSimulatedLocalnet { port, .. } => {
                    if environment.details.read().await.status != EnvironmentStatus::Running {
                        return Err(EnvironmentRuntimeError::Conflict {
                            code: "environment_not_running",
                            message: "Start the network before updating its configuration"
                                .to_owned(),
                        });
                    }

                    let response = reqwest::Client::new()
                        .post(format!("http://127.0.0.1:{port}/acton_setConfigParam"))
                        .timeout(Duration::from_secs(30))
                        .json(&request)
                        .send()
                        .await
                        .map_err(|error| EnvironmentRuntimeError::Internal {
                            code: "config_update_failed",
                            message: format!(
                                "Simulator config update failed: {error}; reload the configuration before retrying"
                            ),
                        })?;
                    let status = response.status();
                    let body: serde_json::Value = response.json().await.map_err(|error| {
                        EnvironmentRuntimeError::Internal {
                            code: "config_update_failed",
                            message: format!("Invalid simulator config response: {error}"),
                        }
                    })?;
                    if !status.is_success() {
                        let message = body["error"]
                            .as_str()
                            .unwrap_or("Simulator could not apply the configuration")
                            .to_owned();
                        return Err(if status == reqwest::StatusCode::CONFLICT {
                            EnvironmentRuntimeError::Conflict {
                                code: "config_update_conflict",
                                message,
                            }
                        } else if status.is_client_error() {
                            EnvironmentRuntimeError::InvalidRequest {
                                code: "invalid_config_parameter",
                                message,
                            }
                        } else {
                            EnvironmentRuntimeError::Internal {
                                code: "config_update_failed",
                                message,
                            }
                        });
                    }
                    let masterchain_seqno = body["result"]["block_seqno"]
                        .as_u64()
                        .and_then(|seqno| u32::try_from(seqno).ok())
                        .ok_or_else(|| EnvironmentRuntimeError::Internal {
                            code: "config_update_failed",
                            message: "Simulator did not return the configuration block".to_owned(),
                        })?;
                    environment.details.write().await.error = None;

                    Ok(NetworkConfigUpdate::Applied {
                        index: request.index,
                        masterchain_seqno,
                    })
                }
            }
        })
    }

    fn localnet_operation(
        &self,
        environment_id: &str,
        operation_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, acton_localnet::Operation> {
        let environment_id = environment_id.to_owned();
        let operation_id = operation_id.to_owned();

        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            ensure_environment_not_deleted(&environment).await?;

            match &environment.driver {
                EnvironmentDriver::FullTonNetwork(driver) => driver
                    .client()
                    .await?
                    .operation(&operation_id)
                    .await
                    .map_err(localnet::error),
                EnvironmentDriver::ActonSimulatedLocalnet { .. } => {
                    Err(EnvironmentRuntimeError::Conflict {
                        code: "environment_config_unavailable",
                        message: "Configuration editing is available for localnet environments"
                            .to_owned(),
                    })
                }
            }
        })
    }

    fn add_full_ton_node(
        &self,
        environment_id: &str,
        request: CreateFullTonNodeRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let driver = full_localnet(&environment)?;
            let client = driver.client().await?;
            let operation = client
                .add_node(&request.name, request.validator, request.copy_state)
                .await
                .map_err(localnet::error)?;
            client.wait(operation).await.map_err(localnet::error)?;
            refresh_full_localnet(
                &environment,
                client.network().await.map_err(localnet::error)?,
            )
            .await;
            Ok(environment.details.read().await.clone())
        })
    }

    fn set_full_ton_node_running(
        &self,
        environment_id: &str,
        node_id: &str,
        running: bool,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        let node_id = node_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let driver = full_localnet(&environment)?;
            let client = driver.client().await?;
            let operation = client
                .node_running(&node_id, running)
                .await
                .map_err(localnet::error)?;
            client.wait(operation).await.map_err(localnet::error)?;
            refresh_full_localnet(
                &environment,
                client.network().await.map_err(localnet::error)?,
            )
            .await;
            Ok(environment.details.read().await.clone())
        })
    }

    fn remove_full_ton_node(
        &self,
        environment_id: &str,
        node_id: &str,
        request: RemoveFullTonNodeRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        let node_id = node_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let driver = full_localnet(&environment)?;
            let client = driver.client().await?;
            let operation = client
                .remove_node(&node_id, request.force)
                .await
                .map_err(localnet::error)?;
            client.wait(operation).await.map_err(localnet::error)?;
            refresh_full_localnet(
                &environment,
                client.network().await.map_err(localnet::error)?,
            )
            .await;
            Ok(environment.details.read().await.clone())
        })
    }

    fn leave_full_ton_validation(
        &self,
        environment_id: &str,
        node_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        let node_id = node_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let driver = full_localnet(&environment)?;
            let client = driver.client().await?;
            let operation = client
                .validation(&node_id, false)
                .await
                .map_err(localnet::error)?;
            client.wait(operation).await.map_err(localnet::error)?;
            refresh_full_localnet(
                &environment,
                client.network().await.map_err(localnet::error)?,
            )
            .await;
            Ok(environment.details.read().await.clone())
        })
    }

    fn enter_full_ton_validation(
        &self,
        environment_id: &str,
        node_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        let node_id = node_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let driver = full_localnet(&environment)?;
            let client = driver.client().await?;
            let operation = client
                .validation(&node_id, true)
                .await
                .map_err(localnet::error)?;
            client.wait(operation).await.map_err(localnet::error)?;
            refresh_full_localnet(
                &environment,
                client.network().await.map_err(localnet::error)?,
            )
            .await;
            Ok(environment.details.read().await.clone())
        })
    }

    fn has_account_import(
        &self,
        id: &str,
        request: ImportAccountsRequest,
    ) -> EnvironmentRuntimeFuture<'_, bool> {
        let id = id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &id).await?;
            full_localnet(&environment)?;
            imports::load(&self.inner, &id, &request)
                .await
                .map(|record| record.is_some())
        })
    }

    fn import_accounts(
        &self,
        id: &str,
        request: ImportAccountsRequest,
    ) -> EnvironmentRuntimeFuture<'_, AdminOperation> {
        let id = id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &id).await?;
            let guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let result = imports::start(&self.inner, &environment, &id, request).await;
            drop(guard);
            result
        })
    }

    fn start_admin(
        &self,
        environment_id: &str,
        request: AdminRequest,
    ) -> EnvironmentRuntimeFuture<'_, AdminOperation> {
        let id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &id).await?;
            full_localnet(&environment)?
                .client()
                .await?
                .start_admin(&request)
                .await
                .map_err(localnet::error)
        })
    }

    fn admin_operation(
        &self,
        environment_id: &str,
        operation_id: Option<&str>,
    ) -> EnvironmentRuntimeFuture<'_, Option<AdminOperation>> {
        let id = environment_id.to_owned();
        let operation_id = operation_id.map(str::to_owned);
        Box::pin(async move {
            let environment = find_environment(&self.inner, &id).await?;
            let client = full_localnet(&environment)?.client().await?;
            let operation = match operation_id {
                Some(id) => client.admin_operation_by_id(&id).await,
                None => client.admin_operation().await,
            }
            .map_err(localnet::error)?;
            drop(client);
            if operation
                .as_ref()
                .is_some_and(|operation| operation.phase == "completed")
            {
                let guard = environment.lifecycle.lock().await;
                imports::reconcile(&self.inner, &environment).await?;
                drop(guard);
            }
            Ok(operation)
        })
    }

    fn list_snapshots(
        &self,
        environment_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, Vec<EnvironmentSnapshot>> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            match &environment.driver {
                EnvironmentDriver::FullTonNetwork(driver) => driver
                    .client()
                    .await?
                    .snapshots()
                    .await
                    .map(|snapshots| snapshots.into_iter().map(Into::into).collect())
                    .map_err(localnet::error),
                EnvironmentDriver::ActonSimulatedLocalnet { db_path, .. } => {
                    snapshots::files(db_path, |store| store.list())
                        .await
                        .map(|snapshots| snapshots.into_iter().map(Into::into).collect())
                }
            }
        })
    }

    fn create_snapshot(
        &self,
        environment_id: &str,
        request: CreateEnvironmentSnapshotRequest,
    ) -> EnvironmentRuntimeFuture<'_, EnvironmentSnapshotOperation> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            if matches!(
                environment.driver,
                EnvironmentDriver::ActonSimulatedLocalnet { .. }
            ) {
                return snapshots::start(
                    Arc::clone(&self.inner),
                    environment,
                    crate::environment::EnvironmentSnapshotOperationKind::Create,
                    request.name,
                    None,
                )
                .await;
            }
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let client = full_localnet(&environment)?.client().await?;
            let operation = client
                .create_snapshot(request.name.as_deref())
                .await
                .map_err(localnet::error)?;
            Ok(localnet::snapshot_operation(&operation))
        })
    }

    fn restore_snapshot(
        &self,
        environment_id: &str,
        snapshot_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, EnvironmentSnapshotOperation> {
        let environment_id = environment_id.to_owned();
        let snapshot_id = snapshot_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            if matches!(
                environment.driver,
                EnvironmentDriver::ActonSimulatedLocalnet { .. }
            ) {
                return snapshots::start(
                    Arc::clone(&self.inner),
                    environment,
                    crate::environment::EnvironmentSnapshotOperationKind::Restore,
                    None,
                    Some(snapshot_id),
                )
                .await;
            }
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            let client = full_localnet(&environment)?.client().await?;
            let operation = client
                .restore_snapshot(&snapshot_id)
                .await
                .map_err(localnet::error)?;
            persist_environment_definition(&self.inner, &environment, true).await?;
            environment.resume_on_startup.store(true, Ordering::Release);
            Ok(localnet::snapshot_operation(&operation))
        })
    }

    fn delete_snapshot(
        &self,
        environment_id: &str,
        snapshot_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, ()> {
        let environment_id = environment_id.to_owned();
        let snapshot_id = snapshot_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;
            if let EnvironmentDriver::ActonSimulatedLocalnet { db_path, .. } = &environment.driver {
                return snapshots::files(db_path, move |store| store.delete(&snapshot_id)).await;
            }
            let EnvironmentDriver::FullTonNetwork(driver) = &environment.driver else {
                return Err(snapshots_unavailable());
            };
            let client = driver.client().await?;
            let operation = client
                .delete_snapshot(&snapshot_id)
                .await
                .map_err(localnet::error)?;
            client.wait(operation).await.map_err(localnet::error)?;
            Ok(())
        })
    }

    fn import_snapshot(
        &self,
        environment_id: &str,
        name: Option<String>,
        json: Vec<u8>,
    ) -> EnvironmentRuntimeFuture<'_, EnvironmentSnapshot> {
        let environment_id = environment_id.to_owned();

        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let _guard = environment.lifecycle.lock().await;
            ensure_environment_not_deleted(&environment).await?;

            let EnvironmentDriver::ActonSimulatedLocalnet { db_path, .. } = &environment.driver
            else {
                return Err(EnvironmentRuntimeError::Conflict {
                    code: "snapshot_import_unavailable",
                    message: "JSON snapshot import is available for simulated environments".into(),
                });
            };

            snapshots::files(db_path, move |store| store.import(&json, name))
                .await
                .map(Into::into)
        })
    }

    fn export_snapshot(
        &self,
        environment_id: &str,
        snapshot_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, Vec<u8>> {
        let environment_id = environment_id.to_owned();
        let snapshot_id = snapshot_id.to_owned();

        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            let EnvironmentDriver::ActonSimulatedLocalnet { db_path, .. } = &environment.driver
            else {
                return Err(EnvironmentRuntimeError::Conflict {
                    code: "snapshot_export_unavailable",
                    message: "JSON snapshot export is available for simulated environments".into(),
                });
            };

            snapshots::files(db_path, move |store| store.export(&snapshot_id)).await
        })
    }

    fn snapshot_operation(
        &self,
        environment_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, Option<EnvironmentSnapshotOperation>> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move {
            let environment = find_environment(&self.inner, &environment_id).await?;
            if matches!(
                environment.driver,
                EnvironmentDriver::ActonSimulatedLocalnet { .. }
            ) {
                return Ok(environment.snapshot_operation.read().await.clone());
            }
            Ok(full_localnet(&environment)?
                .network()
                .await?
                .snapshot_operation
                .as_ref()
                .map(localnet::snapshot_operation))
        })
    }

    fn shutdown(&self) -> EnvironmentRuntimeFuture<'_, ()> {
        Box::pin(async move {
            self.inner.shutting_down.store(true, Ordering::Release);
            self.inner.artifact_coordinator_wakeup.notify_one();
            let environments = self.inner.environments.read().await.clone();
            let mut first_error = None;
            for environment in environments {
                let started = Instant::now();
                let id = environment.details.read().await.id.clone();
                log::info!("operation=studio_shutdown target={id} outcome=stopping");

                match stop_environment(&self.inner, &environment, false).await {
                    Ok(()) => log::info!(
                        "operation=studio_shutdown target={id} duration_ms={} outcome=stopped",
                        started.elapsed().as_millis()
                    ),
                    Err(error) => {
                        log::error!(
                            "operation=studio_shutdown target={id} duration_ms={} outcome=failed error={error}",
                            started.elapsed().as_millis()
                        );
                        if first_error.is_none() {
                            first_error = Some(error);
                        }
                    }
                }
            }
            if let Some(error) = first_error {
                return Err(error);
            }
            Ok(())
        })
    }
}

async fn register_imported_contracts(
    contract_registry: &ContractRegistryStore,
    environment_id: &str,
    imported_accounts: &[FullTonAccountImport],
) -> Result<(), EnvironmentRuntimeError> {
    let registrations = imported_accounts
        .iter()
        .enumerate()
        .map(|(index, account)| {
            let (address, _) = StdAddr::from_str_ext(&account.address, StdAddrFormat::any())
                .map_err(|_| EnvironmentRuntimeError::InvalidRequest {
                    code: "full_ton_import_address_invalid",
                    message: format!("Invalid TON address {}", account.address),
                })?;
            Ok(ContractRegistration {
                canonical_address: address.to_string(),
                display_address: crate::display_account_address(&address),
                name: account
                    .name
                    .as_deref()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .or_else(|| Some(format!("Account {}", index + 1))),
            })
        })
        .collect::<Result<Vec<_>, EnvironmentRuntimeError>>()?;

    contract_registry
        .register_contracts(environment_id, registrations)
        .await
        .map(|_| ())
        .map_err(|error| EnvironmentRuntimeError::Internal {
            code: "environment_contract_registry_failed",
            message: format!("Failed to register imported contracts: {error}"),
        })
}

#[cfg(test)]
mod imported_contract_tests {
    use expect_test::expect;
    use serde_json::json;

    use super::register_imported_contracts;
    use crate::{ContractRegistryStore, FullTonAccountImport};

    #[tokio::test]
    async fn imported_accounts_are_registered_as_named_environment_contracts() {
        let registry = ContractRegistryStore::ephemeral();
        register_imported_contracts(
            &registry,
            "environment-4",
            &[FullTonAccountImport::new(
                "mainnet",
                "EQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAM9c",
            )],
        )
        .await
        .expect("imported contract registration");

        let snapshot = registry
            .snapshot("environment-4")
            .await
            .expect("contract registry snapshot");
        let actual = snapshot
            .contracts
            .iter()
            .map(|(canonical_address, contract)| {
                json!({
                    "address": contract.address,
                    "canonicalAddress": canonical_address,
                    "name": snapshot.address_name(canonical_address),
                })
            })
            .collect::<Vec<_>>();

        expect![[r#"
            [
              {
                "address": "kQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAHTW",
                "canonicalAddress": "0:0000000000000000000000000000000000000000000000000000000000000000",
                "name": "Account 1"
              }
            ]"#]]
        .assert_eq(
            &serde_json::to_string_pretty(&actual).expect("serializable contract registrations"),
        );
    }
}

fn snapshots_unavailable() -> EnvironmentRuntimeError {
    EnvironmentRuntimeError::Conflict {
        code: "environment_snapshots_unavailable",
        message: "Snapshots are available only for localnet environments".to_owned(),
    }
}

async fn resolve_request(
    workspace: &Path,
    request: CreateEnvironmentRequest,
    reserved_ports: &[u16],
) -> Result<
    (
        String,
        EnvironmentConfig,
        Option<acton_localnet::catalog::NetworkDirectory>,
    ),
    EnvironmentRuntimeError,
> {
    let name = validate_environment_name(&request.name)?;
    let config = match request.config {
        CreateEnvironmentConfig::ActonSimulatedLocalnet {
            port,
            mut fork_network,
            fork_block_number,
            accounts,
            rate_limit,
            response_delay_ms,
            block_time_ms,
            no_mining,
            mine_empty_blocks,
        } => {
            validate_requested_port(port)?;
            fork_network = fork_network
                .map(|network| network.trim().to_owned())
                .filter(|network| !network.is_empty());
            if fork_block_number.is_some() && fork_network.is_none() {
                return Err(EnvironmentRuntimeError::InvalidRequest {
                    code: "fork_network_required",
                    message: "Fork network is required when a fork block is selected".to_owned(),
                });
            }
            if rate_limit == Some(0) || response_delay_ms == Some(0) || block_time_ms == Some(0) {
                return Err(EnvironmentRuntimeError::InvalidRequest {
                    code: "environment_limit_invalid",
                    message: "Rate limit, response delay and block time must be greater than zero"
                        .to_owned(),
                });
            }
            if no_mining && mine_empty_blocks {
                return Err(EnvironmentRuntimeError::InvalidRequest {
                    code: "environment_mining_mode_invalid",
                    message: "Empty blocks cannot be mined while automatic mining is disabled"
                        .to_owned(),
                });
            }

            EnvironmentConfig::ActonSimulatedLocalnet {
                port: select_port(FIRST_LOCALNET_PORT, port, reserved_ports)?,
                fork_network,
                fork_block_number,
                accounts: accounts
                    .into_iter()
                    .map(|account| account.trim().to_owned())
                    .filter(|account| !account.is_empty())
                    .collect(),
                rate_limit,
                response_delay_ms,
                block_time_ms,
                no_mining,
                mine_empty_blocks,
            }
        }
        CreateEnvironmentConfig::FullTonNetwork {
            genesis_toml,
            api_v2_port,
            api_v3_port,
            admin_port,
            config_port,
            observability_port,
            block_time_ms,
            election_time_seconds,
            mut imported_accounts,
            accounts,
            startup_wallets,
        } => {
            if accounts
                != startup_wallets
                    .iter()
                    .map(|wallet| wallet.name.clone())
                    .collect::<Vec<_>>()
            {
                return Err(EnvironmentRuntimeError::InvalidRequest {
                    code: "startup_wallet_unresolved",
                    message: "Startup wallets must be resolved before creating the network"
                        .to_owned(),
                });
            }
            let imported_account_bocs = imported_accounts
                .iter()
                .map(|account| {
                    account.shard_account_boc_hex.clone().ok_or_else(|| {
                        EnvironmentRuntimeError::InvalidRequest {
                            code: "full_ton_import_unresolved",
                            message: format!(
                                "Imported account {} has no resolved state",
                                account.address
                            ),
                        }
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let genesis = genesis_toml
                .as_deref()
                .map(acton_localnet::GenesisConfig::parse_toml)
                .transpose()
                .map_err(|error| EnvironmentRuntimeError::InvalidRequest {
                    code: "invalid_genesis",
                    message: format!("{error:#}"),
                })?;
            let mut create_network = acton_localnet::CreateNetwork {
                genesis,
                name: name.clone(),
                block_time_ms,
                election_time_seconds,
                imported_account_bocs,
                startup_wallets,
                ports: acton_localnet::PortOptions {
                    config: config_port,
                    admin: admin_port,
                    api_v2: api_v2_port,
                    api_v3: api_v3_port,
                    observability: observability_port,
                    liteserver: None,
                },
                reserved_ports: reserved_ports.to_vec(),
                ..Default::default()
            };
            let catalog_root = localnet::root(workspace);
            let location = match acton_localnet::catalog::create(
                &catalog_root,
                create_network.clone(),
            )
            .await
            {
                Ok(location) => location,
                Err(acton_localnet::Error::Conflict {
                    code: "network_name_exists",
                    ..
                }) => {
                    // Studio display names belong to Studio. A standalone or orphaned Localton
                    // definition must not make an otherwise free environment name unusable.
                    create_network.name = unique_managed_localnet_name(&name);
                    acton_localnet::catalog::create(&catalog_root, create_network)
                        .await
                        .map_err(localnet::error)?
                }
                Err(error) => return Err(localnet::error(error)),
            };
            for account in &mut imported_accounts {
                account.shard_account_boc_hex = None;
            }
            let config = localnet::configuration(&location.network, imported_accounts);
            return Ok((name, config, Some(location)));
        }
    };
    Ok((name, config, None))
}

fn unique_managed_localnet_name(display_name: &str) -> String {
    let prefix = display_name.chars().take(60).collect::<String>();
    let suffix = uuid::Uuid::new_v4().simple().to_string();

    format!("{prefix} · studio-{}", &suffix[..8])
}

fn validate_requested_port(port: Option<u16>) -> Result<(), EnvironmentRuntimeError> {
    if port == Some(0) {
        return Err(EnvironmentRuntimeError::InvalidRequest {
            code: "environment_port_invalid",
            message: "Environment ports must be greater than zero".to_owned(),
        });
    }
    Ok(())
}

fn validate_environment_name(name: &str) -> Result<String, EnvironmentRuntimeError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(EnvironmentRuntimeError::InvalidRequest {
            code: "environment_name_required",
            message: "Environment name is required".to_owned(),
        });
    }
    if name.chars().count() > 80 {
        return Err(EnvironmentRuntimeError::InvalidRequest {
            code: "environment_name_too_long",
            message: "Environment name must contain at most 80 characters".to_owned(),
        });
    }
    Ok(name.to_owned())
}

fn select_port(
    first_port: u16,
    requested: Option<u16>,
    excluded: &[u16],
) -> Result<u16, EnvironmentRuntimeError> {
    if let Some(port) = requested {
        return if !excluded.contains(&port) && port_is_available(port) {
            Ok(port)
        } else {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_port_unavailable",
                message: format!("Port {port} is already in use"),
            })
        };
    }

    (first_port..=u16::MAX)
        .find(|port| !excluded.contains(port) && port_is_available(*port))
        .ok_or_else(|| EnvironmentRuntimeError::Conflict {
            code: "environment_port_unavailable",
            message: "No local port is available for a new environment".to_owned(),
        })
}

fn port_is_available(port: u16) -> bool {
    StdTcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

async fn reserved_environment_ports(runtime: &LocalProcessRuntimeInner) -> Vec<u16> {
    let environments = runtime.environments.read().await.clone();
    let mut ports = Vec::with_capacity(environments.len() * 5);
    for environment in environments {
        match &environment.details.read().await.config {
            EnvironmentConfig::ActonSimulatedLocalnet { port, .. } => ports.push(*port),
            EnvironmentConfig::FullTonNetwork {
                api_v2_port,
                api_v3_port,
                admin_port,
                config_port,
                observability_port,
                ..
            } => {
                ports.push(*api_v2_port);
                ports.push(*api_v3_port);
                ports.push(*admin_port);
                ports.push(*config_port);
                ports.push(*observability_port);
            }
            EnvironmentConfig::RemoteTonNetwork { .. } => {}
        }
    }
    ports
}

fn runtime_endpoints(config: &EnvironmentConfig) -> EnvironmentEndpoints {
    match config {
        EnvironmentConfig::ActonSimulatedLocalnet { port, .. } => {
            let root = format!("http://127.0.0.1:{port}");
            EnvironmentEndpoints {
                api_v2: Some(format!("{root}/api/v2")),
                api_v3: Some(format!("{root}/api/v3")),
                config: None,
                control: Some(root),
                observability: None,
            }
        }
        EnvironmentConfig::FullTonNetwork {
            api_v2_port,
            api_v3_port,
            admin_port,
            config_port,
            observability_port,
            ..
        } => EnvironmentEndpoints {
            api_v2: Some(format!("http://127.0.0.1:{api_v2_port}/api/v2")),
            api_v3: Some(format!("http://127.0.0.1:{api_v3_port}/api/v3")),
            config: Some(format!("http://127.0.0.1:{config_port}")),
            control: Some(format!("http://127.0.0.1:{admin_port}")),
            observability: Some(format!("http://127.0.0.1:{observability_port}")),
        },
        EnvironmentConfig::RemoteTonNetwork { .. } => EnvironmentEndpoints::default(),
    }
}

fn environment_data_dir(workspace_root: &Path, environment_id: &str) -> PathBuf {
    workspace_root
        .join(".studio")
        .join("environments")
        .join(environment_id)
}

async fn restore_environment(
    runtime: &Arc<LocalProcessRuntimeInner>,
    record: StoredEnvironment,
) -> Result<(), EnvironmentRuntimeError> {
    let data_dir = environment_data_dir(&runtime.workspace_root, &record.id);
    let network = match record.network_id.as_deref() {
        Some(id) => Some(localnet::find_network(&runtime.workspace_root, id).await?),
        None => None,
    };
    let driver = EnvironmentDriver::new(
        &runtime.acton_executable,
        &runtime.workspace_root,
        &data_dir,
        &record.config,
        network,
    )?;
    let runtime_endpoints = runtime_endpoints(&record.config);
    let (status, error, child) = if record.resume_on_startup {
        match driver
            .ensure_restartable()
            .and_then(|()| driver.spawn_start())
        {
            Ok(child) => (EnvironmentStatus::Starting, None, Some(child)),
            Err(error) => {
                tracing::warn!(
                    environment_id = %record.id,
                    %error,
                    "Failed to resume Studio environment"
                );
                (EnvironmentStatus::Failed, Some(error.to_string()), None)
            }
        }
    } else {
        (EnvironmentStatus::Stopped, None, None)
    };
    let environment = Arc::new(LocalEnvironment {
        details: RwLock::new(StudioEnvironment::new(
            record.id,
            record.name,
            status,
            record.config,
            runtime_endpoints,
        )),
        driver,
        child: Mutex::new(child),
        lifecycle: Arc::new(Mutex::new(())),
        snapshot_operation: RwLock::new(None),
        generation: AtomicU64::new(1),
        resume_on_startup: AtomicBool::new(record.resume_on_startup),
        deleted: AtomicBool::new(false),
    });
    if let Some(error) = error {
        environment.details.write().await.error = Some(error);
    }
    runtime
        .environments
        .write()
        .await
        .push(Arc::clone(&environment));
    let should_monitor = environment.child.lock().await.is_some();
    if should_monitor || matches!(environment.driver, EnvironmentDriver::FullTonNetwork(_)) {
        spawn_environment_monitor(Arc::clone(runtime), environment, 1);
    }
    Ok(())
}

async fn persist_environment_definition(
    runtime: &LocalProcessRuntimeInner,
    environment: &LocalEnvironment,
    resume_on_startup: bool,
) -> Result<(), EnvironmentRuntimeError> {
    let details = environment.details.read().await;
    persist_environment(
        &runtime.workspace_root,
        &StoredEnvironment {
            id: details.id.clone(),
            name: details.name.clone(),
            config: details.config.clone(),
            resume_on_startup,
            network_id: network_id(environment),
        },
    )
    .await
}

impl EnvironmentDriver {
    fn new(
        acton_executable: &Path,
        workspace_root: &Path,
        data_dir: &Path,
        config: &EnvironmentConfig,
        network: Option<acton_localnet::catalog::NetworkDirectory>,
    ) -> Result<Self, EnvironmentRuntimeError> {
        match config {
            EnvironmentConfig::ActonSimulatedLocalnet { port, .. } => {
                Ok(Self::ActonSimulatedLocalnet {
                    acton_executable: acton_executable.to_owned(),
                    workspace_root: workspace_root.to_owned(),
                    db_path: data_dir.join("localnet.sqlite"),
                    config: config.clone(),
                    port: *port,
                })
            }
            EnvironmentConfig::FullTonNetwork { .. } => {
                let network = network.ok_or_else(|| EnvironmentRuntimeError::Internal {
                    code: "localnet_binding_missing",
                    message: "Localnet environment has no network reference".to_owned(),
                })?;
                Ok(Self::FullTonNetwork(Box::new(FullLocalnet::new(
                    acton_executable,
                    workspace_root,
                    network,
                ))))
            }
            EnvironmentConfig::RemoteTonNetwork { .. } => {
                Err(EnvironmentRuntimeError::InvalidRequest {
                    code: "external_environment_not_managed",
                    message: "External TON networks are not managed by the local process runtime"
                        .to_owned(),
                })
            }
        }
    }

    fn spawn_start(&self) -> Result<Child, EnvironmentRuntimeError> {
        match self {
            Self::ActonSimulatedLocalnet {
                acton_executable,
                workspace_root,
                db_path,
                config,
                ..
            } => spawn_localnet(acton_executable, workspace_root, db_path.clone(), config),
            Self::FullTonNetwork(driver) => driver.spawn_start(),
        }
    }

    fn ensure_restartable(&self) -> Result<(), EnvironmentRuntimeError> {
        match self {
            Self::ActonSimulatedLocalnet { port, .. } => {
                select_port(*port, Some(*port), &[]).map(|_| ())
            }
            Self::FullTonNetwork(_) => Ok(()),
        }
    }

    async fn stop(&self) -> Result<(), EnvironmentRuntimeError> {
        match self {
            Self::ActonSimulatedLocalnet { .. } => Ok(()),
            Self::FullTonNetwork(driver) => driver.shutdown().await,
        }
    }

    async fn delete(&self) -> Result<(), EnvironmentRuntimeError> {
        match self {
            Self::ActonSimulatedLocalnet { .. } => Ok(()),
            Self::FullTonNetwork(driver) => {
                let client = driver.client().await?;
                let operation = client.delete().await.map_err(localnet::error)?;
                client.wait(operation).await.map_err(localnet::error)?;
                driver.shutdown().await
            }
        }
    }

    async fn monitor(
        &self,
        runtime: Arc<LocalProcessRuntimeInner>,
        environment: Arc<LocalEnvironment>,
        generation: u64,
    ) {
        match self {
            Self::ActonSimulatedLocalnet { port, .. } => {
                monitor_localnet(runtime, environment, generation, *port).await;
            }
            Self::FullTonNetwork(driver) => {
                monitor_full_ton_network(driver, runtime, environment, generation).await;
            }
        }
    }
}

fn spawn_localnet(
    acton_executable: &Path,
    workspace_root: &Path,
    db_path: PathBuf,
    config: &EnvironmentConfig,
) -> Result<Child, EnvironmentRuntimeError> {
    let EnvironmentConfig::ActonSimulatedLocalnet {
        port,
        fork_network,
        fork_block_number,
        accounts,
        rate_limit,
        response_delay_ms,
        block_time_ms,
        no_mining,
        mine_empty_blocks,
    } = config
    else {
        unreachable!("localnet driver requires an Acton simulator configuration");
    };
    let mut command = Command::new(acton_executable);
    command
        .arg("--project-root")
        .arg(workspace_root)
        .arg("simulator")
        .arg("start")
        .arg("--port")
        .arg(port.to_string())
        .arg("--db-path")
        .arg(db_path)
        .current_dir(workspace_root)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .kill_on_drop(true);

    if let Some(fork_network) = fork_network {
        command.arg("--fork-net").arg(fork_network);
    }
    if let Some(fork_block_number) = fork_block_number {
        command
            .arg("--fork-block-number")
            .arg(fork_block_number.to_string());
    }
    // An empty Studio selection must override the CLI's [localnet].accounts defaults too.
    command.arg("--accounts").arg(accounts.join(","));
    if let Some(rate_limit) = rate_limit {
        command.arg("--rate-limit").arg(rate_limit.to_string());
    }
    if let Some(response_delay_ms) = response_delay_ms {
        command
            .arg("--response-delay-ms")
            .arg(response_delay_ms.to_string());
    }
    if let Some(block_time_ms) = block_time_ms {
        command
            .arg("--block-time-ms")
            .arg(block_time_ms.to_string());
    }
    if *no_mining {
        command.arg("--no-mining");
    }
    if *mine_empty_blocks {
        command.arg("--mine-empty-blocks");
    }

    // Studio owns the managed environment lifecycle. Keep the child outside the
    // terminal's foreground process group so one Ctrl+C produces one Studio
    // shutdown sequence instead of one message from every simulator.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;

        command.as_std_mut().process_group(0);
    }

    command
        .spawn()
        .map_err(|error| EnvironmentRuntimeError::Internal {
            code: "environment_start_failed",
            message: format!(
                "Failed to start {} localnet: {error}",
                acton_executable.display()
            ),
        })
}

async fn find_environment(
    runtime: &LocalProcessRuntimeInner,
    environment_id: &str,
) -> Result<Arc<LocalEnvironment>, EnvironmentRuntimeError> {
    let environments = runtime.environments.read().await.clone();
    for environment in environments {
        if environment.details.read().await.id == environment_id {
            return Ok(environment);
        }
    }
    Err(EnvironmentRuntimeError::NotFound {
        environment_id: environment_id.to_owned(),
    })
}

async fn ensure_environment_not_deleted(
    environment: &LocalEnvironment,
) -> Result<(), EnvironmentRuntimeError> {
    if !environment.deleted.load(Ordering::Acquire) {
        return Ok(());
    }
    Err(EnvironmentRuntimeError::NotFound {
        environment_id: environment.details.read().await.id.clone(),
    })
}

fn spawn_environment_monitor(
    runtime: Arc<LocalProcessRuntimeInner>,
    environment: Arc<LocalEnvironment>,
    generation: u64,
) {
    tokio::spawn(async move {
        let monitored_environment = Arc::clone(&environment);
        environment
            .driver
            .monitor(runtime, monitored_environment, generation)
            .await;
    });
}

async fn monitor_localnet(
    runtime: Arc<LocalProcessRuntimeInner>,
    environment: Arc<LocalEnvironment>,
    generation: u64,
    port: u16,
) {
    let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    let ready_deadline = Instant::now() + LOCALNET_READY_TIMEOUT;

    loop {
        if !is_current_generation(&environment, generation) {
            return;
        }
        match child_exit_status(&environment).await {
            Ok(Some(status)) => {
                record_exit(&environment, generation, status).await;
                return;
            }
            Ok(None) => {}
            Err(error) => {
                fail_environment(
                    &environment,
                    generation,
                    format!("Failed to inspect localnet process: {error}"),
                )
                .await;
                return;
            }
        }

        if timeout(LOCALNET_READY_POLL_INTERVAL, TcpStream::connect(address))
            .await
            .is_ok_and(|result| result.is_ok())
        {
            set_environment_status_if_current(
                &environment,
                generation,
                EnvironmentStatus::Running,
                None,
            )
            .await;
            schedule_project_artifact_sync(&runtime);
            break;
        }

        if Instant::now() >= ready_deadline {
            fail_environment(
                &environment,
                generation,
                format!(
                    "Localnet did not become ready on port {port} within {} seconds",
                    LOCALNET_READY_TIMEOUT.as_secs()
                ),
            )
            .await;
            return;
        }
        sleep(LOCALNET_READY_POLL_INTERVAL).await;
    }

    loop {
        sleep(LOCALNET_STATUS_POLL_INTERVAL).await;
        if !is_current_generation(&environment, generation) {
            return;
        }
        match child_exit_status(&environment).await {
            Ok(Some(status)) => {
                record_exit(&environment, generation, status).await;
                return;
            }
            Ok(None) => {}
            Err(error) => {
                fail_environment(
                    &environment,
                    generation,
                    format!("Failed to inspect localnet process: {error}"),
                )
                .await;
                return;
            }
        }
    }
}

async fn monitor_full_ton_network(
    driver: &FullLocalnet,
    runtime: Arc<LocalProcessRuntimeInner>,
    environment: Arc<LocalEnvironment>,
    _generation: u64,
) {
    if driver.monitoring.swap(true, Ordering::AcqRel) {
        return;
    }
    while !runtime.shutting_down.load(Ordering::Acquire)
        && !environment.deleted.load(Ordering::Acquire)
    {
        if let Ok(guard) = environment.lifecycle.try_lock() {
            let previous = environment.details.read().await.status;
            let child_status = child_exit_status(&environment).await;
            match driver.network().await {
                Ok(mut network) => {
                    // Offline inspection can report Stopped with the retained
                    // startup error after the failed owner closes its API. Keep
                    // that failure visible across polls, but let a live retry
                    // retain its Starting intent until it accepts the request.
                    if network.status == acton_localnet::Status::Stopped
                        && network.error.is_some()
                        && (previous == EnvironmentStatus::Failed
                            || matches!(&child_status, Ok(Some(status)) if !status.success()))
                    {
                        network.status = acton_localnet::Status::Failed;
                    }
                    // A freshly launched CLI publishes its service before accepting
                    // start. Keep Studio's pending intent visible through that gap.
                    let pending_start = previous == EnvironmentStatus::Starting
                        && network.status == acton_localnet::Status::Stopped
                        && matches!(child_status, Ok(None));
                    if !pending_start {
                        refresh_full_localnet(&environment, network).await;
                    }
                    if let Err(error) = imports::reconcile(&runtime, &environment).await {
                        log::error!(
                            "operation=account_import target={} outcome=registration_pending error={error}",
                            driver.location.path.display()
                        );
                    }
                    if previous != EnvironmentStatus::Running
                        && environment.details.read().await.status == EnvironmentStatus::Running
                    {
                        schedule_project_artifact_sync(&runtime);
                    }
                }
                Err(error) => {
                    set_environment_status(
                        &environment,
                        EnvironmentStatus::Failed,
                        Some(error.to_string()),
                    )
                    .await
                }
            }
            let has_runtime_diagnostic = environment.details.read().await.error.is_some();
            if let Ok(Some(status)) = child_status
                && !status.success()
                && !has_runtime_diagnostic
            {
                // The persisted network error explains startup failures to the user. Only fall
                // back to the process status when the runtime did not publish that diagnostic.
                set_environment_status(
                    &environment,
                    EnvironmentStatus::Failed,
                    Some(format!(
                        "Acton localnet exited with {status}; full log: {}",
                        driver.location.path.join("owner.log").display()
                    )),
                )
                .await;
            }
            drop(guard);
        }
        sleep(LOCALNET_STATUS_POLL_INTERVAL).await;
    }
}

fn network_id(environment: &LocalEnvironment) -> Option<String> {
    match &environment.driver {
        EnvironmentDriver::FullTonNetwork(driver) => Some(driver.location.network.id.clone()),
        EnvironmentDriver::ActonSimulatedLocalnet { .. } => None,
    }
}

fn full_localnet(environment: &LocalEnvironment) -> Result<&FullLocalnet, EnvironmentRuntimeError> {
    match &environment.driver {
        EnvironmentDriver::FullTonNetwork(driver) => Ok(driver),
        EnvironmentDriver::ActonSimulatedLocalnet { .. } => Err(snapshots_unavailable()),
    }
}

async fn refresh_full_localnet(environment: &LocalEnvironment, network: acton_localnet::Network) {
    let mut details = environment.details.write().await;
    let imported_accounts = match &details.config {
        EnvironmentConfig::FullTonNetwork {
            imported_accounts, ..
        } => imported_accounts.clone(),
        _ => Vec::new(),
    };
    details.config = localnet::configuration(&network, imported_accounts);
    details.runtime_endpoints = runtime_endpoints(&details.config);
    details.status = localnet::status(network.status);
    details.error = network.error;
    details.startup_timings = network.startup_timings;
}

fn schedule_project_artifact_sync(runtime: &Arc<LocalProcessRuntimeInner>) {
    if runtime.shutting_down.load(Ordering::Acquire) {
        return;
    }

    if runtime
        .artifact_coordinator_started
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
        let coordinator_runtime = Arc::clone(runtime);
        tokio::spawn(async move {
            run_project_artifact_coordinator(&coordinator_runtime).await;
            coordinator_runtime
                .artifact_coordinator_started
                .store(false, Ordering::Release);
        });
    }
    runtime.artifact_coordinator_wakeup.notify_one();
}

async fn run_project_artifact_coordinator(runtime: &Arc<LocalProcessRuntimeInner>) {
    let mut state = ArtifactCoordinatorState::default();
    let mut observed_fingerprint = None;
    let mut changed_at = None;
    let mut failed_build_fingerprint = None;
    let mut next_publish_retry = Instant::now();

    loop {
        if runtime.shutting_down.load(Ordering::Acquire) {
            return;
        }
        if !has_artifact_publication_target(runtime).await {
            runtime.artifact_coordinator_wakeup.notified().await;
            failed_build_fingerprint = None;
            next_publish_retry = Instant::now();
            continue;
        }

        let fingerprint = match runtime.artifact_synchronizer.fingerprint().await {
            Ok(fingerprint) => fingerprint,
            Err(error) => {
                tracing::warn!(%error, "Failed to inspect Acton project artifacts");
                wait_for_project_artifact_event(runtime, &mut failed_build_fingerprint).await;
                continue;
            }
        };
        match runtime.artifact_synchronizer.load_history().await {
            Ok(artifacts) => state.refresh_history(artifacts),
            Err(error) => {
                tracing::warn!(%error, "Failed to restore Acton source artifact history");
                wait_for_project_artifact_event(runtime, &mut failed_build_fingerprint).await;
                continue;
            }
        }
        if observed_fingerprint.as_ref() != Some(&fingerprint) {
            observed_fingerprint = Some(fingerprint.clone());
            changed_at = Some(Instant::now());
        }

        let fingerprint_is_stable =
            changed_at.is_some_and(|changed_at| changed_at.elapsed() >= PROJECT_ARTIFACT_DEBOUNCE);
        // Standalone Studio still publishes stored artifacts, but cannot build
        // project sources until an Acton manifest appears in the workspace.
        if fingerprint_is_stable
            && runtime.workspace_root.join("Acton.toml").is_file()
            && !state.is_current_fingerprint(&fingerprint)
            && failed_build_fingerprint.as_ref() != Some(&fingerprint)
            && has_artifact_publication_target(runtime).await
        {
            match runtime.artifact_synchronizer.build_and_store().await {
                Ok(_) => match runtime.artifact_synchronizer.fingerprint().await {
                    Ok(after_build) => {
                        let history = match runtime.artifact_synchronizer.load_history().await {
                            Ok(history) => history,
                            Err(error) => {
                                tracing::warn!(
                                    %error,
                                    "Failed to restore Acton source artifact history after build"
                                );
                                wait_for_project_artifact_event(
                                    runtime,
                                    &mut failed_build_fingerprint,
                                )
                                .await;
                                continue;
                            }
                        };
                        if state.commit_if_stable(fingerprint.clone(), &after_build, history) {
                            failed_build_fingerprint = None;
                            next_publish_retry = Instant::now();
                        } else {
                            observed_fingerprint = Some(after_build);
                            changed_at = Some(Instant::now());
                            continue;
                        }
                    }
                    Err(error) => {
                        tracing::warn!(
                            %error,
                            "Failed to verify Acton project inputs after building artifacts"
                        );
                        observed_fingerprint = None;
                        changed_at = None;
                        wait_for_project_artifact_event(runtime, &mut failed_build_fingerprint)
                            .await;
                        continue;
                    }
                },
                Err(error) => {
                    tracing::warn!(%error, "Failed to build Acton project artifacts");
                    failed_build_fingerprint = Some(fingerprint.clone());
                }
            }
        }

        if state.current.is_some() && Instant::now() >= next_publish_retry {
            let had_failures = publish_current_artifact_revision(runtime, &mut state).await;
            next_publish_retry = if had_failures {
                Instant::now() + PROJECT_ARTIFACT_PUBLISH_RETRY_INTERVAL
            } else {
                Instant::now()
            };
        }

        wait_for_project_artifact_event(runtime, &mut failed_build_fingerprint).await;
    }
}

async fn wait_for_project_artifact_event(
    runtime: &Arc<LocalProcessRuntimeInner>,
    failed_build_fingerprint: &mut Option<ProjectFingerprint>,
) {
    tokio::select! {
        () = runtime.artifact_coordinator_wakeup.notified() => {
            *failed_build_fingerprint = None;
        }
        () = sleep(PROJECT_ARTIFACT_POLL_INTERVAL) => {}
    }
}

async fn publish_current_artifact_revision(
    runtime: &Arc<LocalProcessRuntimeInner>,
    state: &mut ArtifactCoordinatorState,
) -> bool {
    let Some(revision_id) = state.current.as_ref().map(|revision| revision.id) else {
        return false;
    };
    let mut had_failures = false;
    for (environment_id, generation) in artifact_publication_targets(runtime).await {
        if !state.needs_publish(&environment_id, generation) {
            continue;
        }
        let revision = state.current.as_ref().expect("revision exists");
        let result = runtime
            .contract_registry
            .register_verified_sources(&environment_id, &revision.artifacts)
            .await;
        match result {
            Ok(()) => {
                state.mark_published(environment_id.clone(), generation, revision_id);
                tracing::debug!(
                    environment_id,
                    artifact_count = state
                        .current
                        .as_ref()
                        .map_or(0, |revision| revision.artifacts.len()),
                    revision = revision_id,
                    "Synchronized Acton project artifacts"
                );
            }
            Err(error) => {
                had_failures = true;
                tracing::warn!(
                    environment_id,
                    %error,
                    "Failed to register Acton project artifacts"
                );
            }
        }
    }
    had_failures
}

async fn artifact_publication_targets(runtime: &LocalProcessRuntimeInner) -> Vec<(String, u64)> {
    let mut targets = runtime
        .persistent_artifact_targets
        .iter()
        .cloned()
        .map(|environment_id| (environment_id, 0))
        .collect::<HashMap<_, _>>();
    let environments = runtime.environments.read().await.clone();
    for environment in environments {
        let environment_id = {
            let details = environment.details.read().await;
            (details.status == EnvironmentStatus::Running).then(|| details.id.clone())
        };
        if let Some(environment_id) = environment_id {
            let generation = environment.generation.load(Ordering::Acquire);
            targets.insert(environment_id, generation);
        }
    }
    targets.into_iter().collect()
}

async fn has_artifact_publication_target(runtime: &LocalProcessRuntimeInner) -> bool {
    !artifact_publication_targets(runtime).await.is_empty()
}

async fn child_exit_status(environment: &LocalEnvironment) -> std::io::Result<Option<ExitStatus>> {
    let mut child = environment.child.lock().await;
    let Some(process) = child.as_mut() else {
        return Ok(None);
    };
    let status = process.try_wait()?;
    if status.is_some() {
        child.take();
    }
    drop(child);
    Ok(status)
}

async fn record_exit(environment: &LocalEnvironment, generation: u64, status: ExitStatus) {
    set_environment_status_if_current(
        environment,
        generation,
        EnvironmentStatus::Failed,
        Some(format!("Localnet exited with {status}")),
    )
    .await;
}

async fn stop_environment(
    runtime: &LocalProcessRuntimeInner,
    environment: &LocalEnvironment,
    persist_intent: bool,
) -> Result<(), EnvironmentRuntimeError> {
    let _lifecycle_guard = environment.lifecycle.lock().await;
    ensure_environment_not_deleted(environment).await?;
    let current_status = environment.details.read().await.status;
    if current_status == EnvironmentStatus::Stopped
        && !matches!(environment.driver, EnvironmentDriver::FullTonNetwork(_))
    {
        if persist_intent {
            persist_environment_definition(runtime, environment, false).await?;
            environment
                .resume_on_startup
                .store(false, Ordering::Release);
        }
        return Ok(());
    }

    environment.generation.fetch_add(1, Ordering::AcqRel);
    set_environment_status(environment, EnvironmentStatus::Stopping, None).await;
    let result = async {
        terminate_child(environment).await?;
        environment.driver.stop().await
    }
    .await;
    if let Err(error) = result {
        set_environment_status(
            environment,
            EnvironmentStatus::Failed,
            Some(error.to_string()),
        )
        .await;
        return Err(error);
    }
    if persist_intent {
        persist_environment_definition(runtime, environment, false).await?;
        environment
            .resume_on_startup
            .store(false, Ordering::Release);
    }
    set_environment_status(environment, EnvironmentStatus::Stopped, None).await;
    Ok(())
}

async fn delete_environment_runtime(
    runtime: &LocalProcessRuntimeInner,
    environment: &LocalEnvironment,
) -> Result<(), EnvironmentRuntimeError> {
    let _lifecycle_guard = environment.lifecycle.lock().await;
    ensure_environment_not_deleted(environment).await?;
    environment.generation.fetch_add(1, Ordering::AcqRel);
    set_environment_status(environment, EnvironmentStatus::Stopping, None).await;
    terminate_child(environment).await?;
    if let Err(error) = environment.driver.delete().await {
        set_environment_status(
            environment,
            EnvironmentStatus::Failed,
            Some(error.to_string()),
        )
        .await;
        return Err(error);
    }
    set_environment_status(environment, EnvironmentStatus::Stopped, None).await;
    let environment_id = environment.details.read().await.id.clone();
    let data_dir = environment_data_dir(&runtime.workspace_root, &environment_id);
    if let Err(error) = tokio::fs::remove_dir_all(&data_dir).await
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(EnvironmentRuntimeError::Internal {
            code: "environment_storage_delete_failed",
            message: format!(
                "Failed to delete environment storage at {}: {error}",
                data_dir.display()
            ),
        });
    }
    environment.deleted.store(true, Ordering::Release);
    runtime
        .environments
        .write()
        .await
        .retain(|candidate| !std::ptr::eq(candidate.as_ref(), environment));
    Ok(())
}

async fn restart_environment(
    runtime: &Arc<LocalProcessRuntimeInner>,
    environment: &Arc<LocalEnvironment>,
) -> Result<StudioEnvironment, EnvironmentRuntimeError> {
    let _lifecycle_guard = environment.lifecycle.lock().await;
    restart_environment_locked(runtime, environment).await
}

// Callers hold the lifecycle lock through startup and any pending snapshot restoration.
async fn restart_environment_locked(
    runtime: &Arc<LocalProcessRuntimeInner>,
    environment: &Arc<LocalEnvironment>,
) -> Result<StudioEnvironment, EnvironmentRuntimeError> {
    ensure_environment_not_deleted(environment).await?;
    let details = environment.details.read().await.clone();
    if !matches!(
        details.status,
        EnvironmentStatus::Stopped | EnvironmentStatus::Failed
    ) {
        return Err(EnvironmentRuntimeError::Conflict {
            code: "environment_not_restartable",
            message: format!(
                "Environment {} must be stopped before it can be restarted",
                details.name
            ),
        });
    }

    persist_environment_definition(runtime, environment, true).await?;
    environment.resume_on_startup.store(true, Ordering::Release);
    if let Err(error) = environment.driver.ensure_restartable() {
        set_environment_status(
            environment,
            EnvironmentStatus::Failed,
            Some(error.to_string()),
        )
        .await;
        return Err(error);
    }
    environment.generation.fetch_add(1, Ordering::AcqRel);
    terminate_child(environment).await?;
    let child = match environment.driver.spawn_start() {
        Ok(child) => child,
        Err(error) => {
            set_environment_status(
                environment,
                EnvironmentStatus::Failed,
                Some(error.to_string()),
            )
            .await;
            return Err(error);
        }
    };
    *environment.child.lock().await = Some(child);
    let generation = environment.generation.load(Ordering::Acquire);
    set_environment_status(environment, EnvironmentStatus::Starting, None).await;
    spawn_environment_monitor(Arc::clone(runtime), Arc::clone(environment), generation);
    Ok(environment.details.read().await.clone())
}

fn is_current_generation(environment: &LocalEnvironment, generation: u64) -> bool {
    environment.generation.load(Ordering::Acquire) == generation
}

async fn set_environment_status_if_current(
    environment: &LocalEnvironment,
    generation: u64,
    status: EnvironmentStatus,
    error: Option<String>,
) {
    let mut details = environment.details.write().await;
    if environment.generation.load(Ordering::Acquire) == generation {
        details.status = status;
        details.error = error;
    }
}

async fn fail_environment(environment: &LocalEnvironment, generation: u64, error: String) {
    let _lifecycle_guard = environment.lifecycle.lock().await;
    if !is_current_generation(environment, generation) {
        return;
    }
    if let Err(cleanup) = terminate_child(environment).await {
        tracing::warn!(%cleanup, "Environment cleanup after failure did not complete");
    }
    set_environment_status_if_current(
        environment,
        generation,
        EnvironmentStatus::Failed,
        Some(error),
    )
    .await;
}

async fn terminate_child(environment: &LocalEnvironment) -> Result<(), EnvironmentRuntimeError> {
    let process = environment.child.lock().await.take();
    let Some(mut process) = process else {
        return Ok(());
    };
    match &environment.driver {
        EnvironmentDriver::FullTonNetwork(driver) => driver.shutdown_started(&mut process).await?,
        EnvironmentDriver::ActonSimulatedLocalnet { .. } => {
            let _ = process.start_kill();
            let _ = process.wait().await;
        }
    }
    Ok(())
}

async fn set_environment_status(
    environment: &LocalEnvironment,
    status: EnvironmentStatus,
    error: Option<String>,
) {
    let mut details = environment.details.write().await;
    details.status = status;
    details.error = error;
}

#[cfg(test)]
mod external_environment_tests {
    use std::path::Path;

    use expect_test::expect;
    use tempfile::tempdir;

    use crate::environment::PublicTonNetwork;

    use super::{EnvironmentConfig, EnvironmentDriver, EnvironmentRuntimeError};

    #[test]
    fn external_environment_is_rejected_without_materializing_a_data_directory() {
        let workspace = tempdir().expect("temporary workspace");
        let data_dir = workspace.path().join("testnet");
        let result = EnvironmentDriver::new(
            Path::new("acton"),
            workspace.path(),
            &data_dir,
            &EnvironmentConfig::RemoteTonNetwork {
                network: PublicTonNetwork::Testnet,
            },
            None,
        );
        let error = match result {
            Ok(_) => "unexpected success".to_owned(),
            Err(EnvironmentRuntimeError::InvalidRequest { code, message }) => {
                format!("{code} ({message})")
            }
            Err(error) => format!("unexpected error ({error})"),
        };
        let actual = format!(
            "result: {error}\ndata directory exists: {}",
            data_dir.exists()
        );

        expect![[r"result: external_environment_not_managed (External TON networks are not managed by the local process runtime)
data directory exists: false"]]
        .assert_eq(&actual);
    }
}

#[cfg(test)]
mod artifact_coordinator_tests {
    use std::fs;

    use serde_json::json;
    use tempfile::tempdir;

    use super::{
        ArtifactCoordinatorState, ProjectArtifactSynchronizer, VerifiedSourceRegistration,
    };

    #[tokio::test]
    async fn unstable_builds_are_discarded_and_publish_revisions_never_move_backwards() {
        let temp = tempdir().expect("temp directory");
        fs::write(temp.path().join("Acton.toml"), "[contracts]\n").expect("manifest");
        let contract_path = temp.path().join("counter.tolk");
        fs::write(&contract_path, "fun main() {}\n").expect("initial source");
        let synchronizer = ProjectArtifactSynchronizer::new("acton", temp.path());
        let before_build = synchronizer.fingerprint().await.expect("before build");
        fs::write(&contract_path, "fun noop() {}\n").expect("changed source");
        let after_build = synchronizer.fingerprint().await.expect("after build");

        let mut state = ArtifactCoordinatorState::default();
        assert!(!state.commit_if_stable(
            before_build,
            &after_build,
            vec![VerifiedSourceRegistration {
                code_hash: "stale".to_owned(),
                source: json!({"revision": "stale"}),
            }],
        ));
        assert!(state.current.is_none());

        assert!(state.commit_if_stable(
            after_build.clone(),
            &after_build,
            vec![VerifiedSourceRegistration {
                code_hash: "revision-1".to_owned(),
                source: json!({"revision": 1}),
            }],
        ));
        let revision_1 = state.current.as_ref().expect("first revision").id;
        state.mark_published("environment-1".to_owned(), 1, revision_1);
        assert!(!state.needs_publish("environment-1", 1));
        assert!(state.needs_publish("environment-1", 2));

        fs::write(&contract_path, "fun next() {}\n").expect("next source");
        let next_fingerprint = synchronizer.fingerprint().await.expect("next fingerprint");
        assert!(state.commit_if_stable(
            next_fingerprint.clone(),
            &next_fingerprint,
            vec![VerifiedSourceRegistration {
                code_hash: "revision-2".to_owned(),
                source: json!({"revision": 2}),
            }],
        ));
        let revision_2 = state.current.as_ref().expect("second revision").id;
        state.mark_published("environment-1".to_owned(), 1, revision_1);
        assert!(state.needs_publish("environment-1", 1));
        state.mark_published("environment-1".to_owned(), 1, revision_2);
        assert!(!state.needs_publish("environment-1", 1));
    }

    #[test]
    fn restored_history_is_published_before_a_workspace_rebuild() {
        let mut state = ArtifactCoordinatorState::default();
        state.refresh_history(vec![
            VerifiedSourceRegistration {
                code_hash: "old-code".to_owned(),
                source: json!({"bundle": "old"}),
            },
            VerifiedSourceRegistration {
                code_hash: "new-code".to_owned(),
                source: json!({"bundle": "new"}),
            },
        ]);

        assert!(state.current.is_some());
        assert!(state.needs_publish("environment-1", 1));
        assert!(
            state
                .current
                .as_ref()
                .expect("history revision")
                .fingerprint
                .is_none()
        );
    }
}
