use std::collections::BTreeSet;
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex as StdMutex};

use axum::Router;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, Query, Request, State};
#[cfg(not(debug_assertions))]
use axum::http::Uri;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE, LOCATION};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{any, get, post};
use base64::Engine;
use futures::StreamExt;
#[cfg(not(debug_assertions))]
use include_dir::{Dir, include_dir};
use rston::models::{Base64StdAddrFlags, DisplayBase64StdAddr, StdAddr, StdAddrFormat};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
#[cfg(debug_assertions)]
use tower_http::services::{ServeDir, ServeFile};

pub use acton_localnet::{AdminOperation, AdminRequest};
mod api_calls;
mod contract_facade;
mod contract_registry;
mod contract_source_artifact;
mod environment;
mod environment_catalog;
mod environment_store;
mod genesis;
mod local_artifacts;
mod local_process;
mod local_test_process;
mod localnet;
mod network_activity;
mod network_config;
mod openapi;
mod test_api;
mod test_run;
mod test_runtime;
mod testnet_faucet;
mod wallet;

pub use api_calls::{
    ApiCallFamily, ApiCallLogSnapshot, ApiCallRecord, ApiCallSource, ApiCallStatus, ApiCallType,
};
pub use contract_registry::ContractRegistryStore;
pub use contract_source_artifact::{
    CONTRACT_SOURCE_HISTORY_PATH, ContractSourceArtifact, ContractSourceArtifactError,
    ContractSourceArtifactStore,
};
pub use environment::{
    CreateEnvironmentConfig, CreateEnvironmentRequest, CreateEnvironmentSnapshotRequest,
    CreateFullTonNodeRequest, EnvironmentCapability, EnvironmentConfig, EnvironmentEndpoints,
    EnvironmentLifecycle, EnvironmentNetwork, EnvironmentRuntime, EnvironmentRuntimeError,
    EnvironmentRuntimeFuture, EnvironmentSnapshot, EnvironmentSnapshotOperation,
    EnvironmentSnapshotOperationKind, EnvironmentSnapshotOperationPhase,
    EnvironmentStartupOperation, EnvironmentStartupState, EnvironmentStartupTimings,
    EnvironmentStatus, FullTonAccountImport, FullTonNode, ImportAccountsRequest,
    NetworkConfigUpdate, PublicTonNetwork, RemoveFullTonNodeRequest, StudioEnvironment,
    UpdateEnvironmentRequest,
};
pub use environment_catalog::{
    MAINNET_ENVIRONMENT_ID, PUBLIC_TON_ENVIRONMENT_IDS, TESTNET_ENVIRONMENT_ID,
};
pub use local_process::LocalProcessEnvironmentRuntime;
pub use local_test_process::LocalProcessTestRunRuntime;
pub use openapi::openapi;
pub use test_run::{
    STUDIO_TEST_RUN_FORMAT_VERSION, STUDIO_TEST_RUNS_PATH, StartTestRunRequest,
    StudioDaemonDescriptor, StudioTestDuration, StudioTestExecutionLogs, StudioTestReport,
    TestDescriptorSummary, TestIdentity, TestOutputStream, TestRunEvent, TestRunEventEnvelope,
    TestRunOutput, TestRunRecord, TestRunSource, TestRunStats, TestRunStatus, TestRunStreamEvent,
    TestRunSummary, is_valid_test_run_id, load_studio_daemon_descriptor, load_test_runs,
    new_test_run_id, persist_studio_daemon_descriptor, persist_test_run,
    remove_studio_daemon_descriptor, studio_daemon_descriptor_path, test_artifact_dir,
    test_contract_artifact_file_name, test_history_dir, test_output_paths, test_trace_dir,
};
pub use test_runtime::{TestRunRuntime, TestRunRuntimeError, TestRunRuntimeFuture};
pub use wallet::{
    SignWalletRequest, SignWalletResponse, StudioWallet, WalletRuntime, WalletRuntimeError,
    WalletRuntimeFuture,
};

pub const DEFAULT_STUDIO_PORT: u16 = 3015;
pub const STUDIO_API_VERSION: u32 = 1;
pub const STUDIO_ENVIRONMENTS_PATH: &str = "/api/v1/environments";
pub const STUDIO_HEALTH_PATH: &str = "/api/v1/health";
pub const STUDIO_INFO_PATH: &str = "/api/v1/info";
pub const STUDIO_OPENAPI_PATH: &str = "/api/v1/openapi.json";
pub const STUDIO_WALLETS_PATH_SUFFIX: &str = "/wallets";
pub const DEFAULT_TESTNET_FAUCET_URL: &str = "https://faucet.ton.org/";

const MAX_DEPLOYMENT_SUBMISSION_BODY_BYTES: usize = 4 * 1024 * 1024;
const TONCENTER_API_KEY_HEADER: &str = "x-api-key";

#[cfg(not(debug_assertions))]
static UI_DIR: Dir<'static> =
    include_dir!("$CARGO_MANIFEST_DIR/../../packages/studio-ui/dist/.embedded");

#[derive(Clone, Debug)]
pub struct StudioWorkspace {
    name: String,
    root: PathBuf,
    wallet_names: Vec<String>,
    default_startup_accounts: Vec<String>,
}

impl StudioWorkspace {
    pub fn new(name: impl Into<String>, root: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            root: root.into(),
            wallet_names: Vec::new(),
            default_startup_accounts: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_wallet_names(mut self, wallet_names: Vec<String>) -> Self {
        self.wallet_names = wallet_names;
        self
    }

    /// Supplies the create form's initial selection, never defaults for runtime requests.
    /// Studio must honor an explicitly cleared selection independently of project CLI settings.
    #[must_use]
    pub fn with_default_startup_accounts(mut self, accounts: Vec<String>) -> Self {
        self.default_startup_accounts = accounts;
        self
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn wallet_names(&self) -> &[String] {
        &self.wallet_names
    }
}

#[derive(Clone)]
pub struct StudioServerConfig {
    server_version: String,
    workspace: Option<StudioWorkspace>,
    attached_environments: Vec<StudioEnvironment>,
    toncenter_api_keys: PublicToncenterApiKeys,
    testnet_faucet_url: reqwest::Url,
}

impl StudioServerConfig {
    pub fn new(server_version: impl Into<String>) -> Self {
        Self {
            server_version: server_version.into(),
            workspace: None,
            attached_environments: Vec::new(),
            toncenter_api_keys: PublicToncenterApiKeys::from_environment(),
            testnet_faucet_url: reqwest::Url::parse(DEFAULT_TESTNET_FAUCET_URL)
                .expect("default Testnet faucet URL must be valid"),
        }
    }

    #[must_use]
    pub fn with_workspace(mut self, workspace: StudioWorkspace) -> Self {
        self.workspace = Some(workspace);
        self
    }

    /// Attach operator-configured networks without taking ownership of their lifecycle.
    /// IDs must be unique and reserved from the managed runtime's namespace.
    #[must_use]
    pub fn with_attached_environments(mut self, environments: Vec<StudioEnvironment>) -> Self {
        self.attached_environments = environments;
        self
    }

    #[must_use]
    pub fn with_toncenter_api_key(
        mut self,
        network: PublicTonNetwork,
        api_key: impl AsRef<str>,
    ) -> Self {
        self.toncenter_api_keys
            .set(network, sensitive_header_value(api_key.as_ref()));
        self
    }

    /// Replaces the fixed upstream used by the guest Testnet faucet proxy.
    ///
    /// Production Studio uses [`DEFAULT_TESTNET_FAUCET_URL`]. Tests and private
    /// distributions can provide a controlled compatible service without exposing
    /// an arbitrary proxy target through the HTTP API.
    #[must_use]
    pub fn with_testnet_faucet_url(mut self, url: reqwest::Url) -> Self {
        self.testnet_faucet_url = url;
        self
    }
}

#[derive(Clone, Default)]
struct PublicToncenterApiKeys {
    testnet: Option<HeaderValue>,
    mainnet: Option<HeaderValue>,
}

impl PublicToncenterApiKeys {
    /// Loads public-network credentials once when the Studio server is configured.
    ///
    /// Distributed binaries carry application keys supplied at compile time.
    /// Runtime keys take precedence so operators can replace them without rebuilding.
    /// These defaults only authenticate Studio's requests to the public `TON Center` APIs.
    fn from_environment() -> Self {
        let mut keys = Self::default();

        for descriptor in environment_catalog::PUBLIC_TON_NETWORKS {
            let embedded = match descriptor.network {
                PublicTonNetwork::Testnet => {
                    option_env!("ACTON_STUDIO_TONCENTER_TESTNET_API_KEY")
                }
                PublicTonNetwork::Mainnet => {
                    option_env!("ACTON_STUDIO_TONCENTER_MAINNET_API_KEY")
                }
            };
            let value = std::env::var(descriptor.api_key_environment_variable)
                .ok()
                .and_then(|value| sensitive_header_value(&value))
                .or_else(|| embedded.and_then(sensitive_header_value));
            keys.set(descriptor.network, value);
        }

        keys
    }

    fn set(&mut self, network: PublicTonNetwork, value: Option<HeaderValue>) {
        match network {
            PublicTonNetwork::Testnet => self.testnet = value,
            PublicTonNetwork::Mainnet => self.mainnet = value,
        }
    }

    const fn get(&self, network: PublicTonNetwork) -> Option<&HeaderValue> {
        match network {
            PublicTonNetwork::Testnet => self.testnet.as_ref(),
            PublicTonNetwork::Mainnet => self.mainnet.as_ref(),
        }
    }

    fn for_environment(&self, environment: &StudioEnvironment) -> Option<&HeaderValue> {
        self.get(public_ton_network(environment)?)
    }
}

#[derive(Clone)]
pub struct StudioServer {
    config: StudioServerConfig,
    contract_registry: ContractRegistryStore,
    api_calls: api_calls::ApiCallLog,
    environment_runtime: Arc<dyn EnvironmentRuntime>,
    test_run_runtime: Arc<dyn TestRunRuntime>,
    wallet_runtime: Arc<dyn WalletRuntime>,
}

impl StudioServer {
    #[must_use]
    pub fn new(config: StudioServerConfig) -> Self {
        let managed_environment_runtime: Arc<dyn EnvironmentRuntime> =
            Arc::new(environment::EmptyEnvironmentRuntime);
        let attached_environments = config.attached_environments.clone();
        Self {
            config,
            contract_registry: ContractRegistryStore::ephemeral(),
            api_calls: api_calls::ApiCallLog::default(),
            environment_runtime: Arc::new(environment_catalog::EnvironmentCatalogRuntime::new(
                managed_environment_runtime,
                attached_environments,
            )),
            test_run_runtime: Arc::new(test_runtime::EmptyTestRunRuntime::new()),
            wallet_runtime: Arc::new(wallet::EmptyWalletRuntime),
        }
    }

    #[must_use]
    pub fn with_contract_registry(mut self, contract_registry: ContractRegistryStore) -> Self {
        self.contract_registry = contract_registry;
        self
    }

    #[must_use]
    pub fn with_test_run_runtime<R>(mut self, test_run_runtime: R) -> Self
    where
        R: TestRunRuntime + 'static,
    {
        self.test_run_runtime = Arc::new(test_run_runtime);
        self
    }

    #[must_use]
    pub fn with_environment_runtime<R>(mut self, environment_runtime: R) -> Self
    where
        R: EnvironmentRuntime + 'static,
    {
        self.environment_runtime = Arc::new(environment_catalog::EnvironmentCatalogRuntime::new(
            Arc::new(environment_runtime),
            self.config.attached_environments.clone(),
        ));
        self
    }

    #[must_use]
    pub fn with_wallet_runtime<R>(mut self, wallet_runtime: R) -> Self
    where
        R: WalletRuntime + 'static,
    {
        self.wallet_runtime = Arc::new(wallet_runtime);
        self
    }

    #[must_use]
    pub const fn workspace(&self) -> Option<&StudioWorkspace> {
        self.config.workspace.as_ref()
    }

    pub fn router(&self) -> Router {
        let state = StudioState {
            info: StudioInfo {
                protocol_version: STUDIO_API_VERSION,
                server_version: self.config.server_version.clone(),
                workspace: self
                    .config
                    .workspace
                    .as_ref()
                    .map(|workspace| WorkspaceInfo {
                        name: workspace.name.clone(),
                        wallet_names: workspace.wallet_names.clone(),
                        default_startup_accounts: workspace.default_startup_accounts.clone(),
                    }),
            },
            contract_registry: self.contract_registry.clone(),
            api_calls: self.api_calls.clone(),
            environment_runtime: Arc::clone(&self.environment_runtime),
            test_run_runtime: Arc::clone(&self.test_run_runtime),
            wallet_runtime: Arc::clone(&self.wallet_runtime),
            http_client: reqwest::Client::builder()
                .use_rustls_tls()
                .build()
                .expect("Studio HTTP client must build"),
            toncenter_api_keys: self.config.toncenter_api_keys.clone(),
            testnet_faucet_url: self.config.testnet_faucet_url.clone(),
        };
        let api = Router::new()
            .route("/genesis", post(genesis::parse))
            .route("/openapi.json", get(openapi::handler))
            .route("/health", get(health))
            .route("/info", get(info))
            .route(
                "/environments",
                get(list_environments).post(create_environment),
            )
            .route(
                "/environments/{environment_id}",
                get(get_environment)
                    .patch(update_environment)
                    .delete(delete_environment),
            )
            .route(
                "/environments/{environment_id}/nodes",
                post(add_full_ton_node),
            )
            .route(
                "/environments/{environment_id}/nodes/{node_id}",
                axum::routing::delete(remove_full_ton_node),
            )
            .route(
                "/environments/{environment_id}/nodes/{node_id}/start",
                post(start_full_ton_node),
            )
            .route(
                "/environments/{environment_id}/nodes/{node_id}/stop",
                post(stop_full_ton_node),
            )
            .route(
                "/environments/{environment_id}/nodes/{node_id}/leave-validation",
                post(leave_full_ton_validation),
            )
            .route(
                "/environments/{environment_id}/nodes/{node_id}/enter-validation",
                post(enter_full_ton_validation),
            )
            .route(
                "/environments/{environment_id}/stop",
                post(stop_environment),
            )
            .route(
                "/environments/{environment_id}/restart",
                post(restart_environment),
            )
            .route(
                "/environments/{environment_id}/network/config",
                post(network_config::update),
            )
            .route(
                "/environments/{environment_id}/network/activity",
                get(network_activity::get).put(network_activity::save),
            )
            .route(
                "/environments/{environment_id}/network/activity/start",
                post(network_activity::start),
            )
            .route(
                "/environments/{environment_id}/network/activity/stop",
                post(network_activity::stop),
            )
            .route(
                "/environments/{environment_id}/localnet-operations/{operation_id}",
                get(network_config::operation),
            )
            .route(
                "/environments/{environment_id}/health",
                get(get_environment_health),
            )
            .route(
                "/environments/{environment_id}/startup",
                get(get_environment_startup),
            )
            .route(
                "/environments/{environment_id}/snapshots",
                get(list_environment_snapshots).post(create_environment_snapshot),
            )
            .route(
                "/environments/{environment_id}/snapshots/import",
                post(import_environment_snapshot).layer(DefaultBodyLimit::max(256 * 1024 * 1024)),
            )
            .route(
                "/environments/{environment_id}/snapshots/{snapshot_id}/download",
                get(export_environment_snapshot),
            )
            .route(
                "/environments/{environment_id}/snapshots/{snapshot_id}",
                axum::routing::delete(delete_environment_snapshot),
            )
            .route(
                "/environments/{environment_id}/snapshots/{snapshot_id}/restore",
                post(restore_environment_snapshot),
            )
            .route(
                "/environments/{environment_id}/snapshot-operation",
                get(get_environment_snapshot_operation),
            )
            .route(
                "/environments/{environment_id}/imports",
                post(import_environment_accounts),
            )
            .route(
                "/environments/{environment_id}/admin",
                get(get_admin_operation)
                    .post(start_admin_operation)
                    .layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
            )
            .route("/environments/{environment_id}/wallets", get(list_wallets))
            .route(
                "/environments/{environment_id}/wallets/{wallet_name}/sign",
                post(sign_wallet),
            )
            .route(
                "/environments/{environment_id}/api-calls",
                get(get_environment_api_calls),
            )
            .route(
                "/environments/{environment_id}/rpc",
                any(proxy_environment_rpc_root),
            )
            .route(
                "/environments/{environment_id}/rpc/{*path}",
                any(proxy_environment_rpc),
            )
            .route(
                "/environments/{environment_id}/observability/{*path}",
                any(proxy_environment_observability),
            )
            .merge(testnet_faucet::router())
            .merge(test_api::router())
            .fallback(api_not_found);
        let app = Router::new()
            .nest("/api/v1", api)
            .route("/api", any(api_not_found))
            .route("/api/{*path}", any(api_not_found))
            .with_state(state);

        #[cfg(debug_assertions)]
        {
            let dist_path = PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../packages/studio-ui/dist"
            ));
            app.fallback_service(
                ServeDir::new(&dist_path).fallback(ServeFile::new(dist_path.join("index.html"))),
            )
        }

        #[cfg(not(debug_assertions))]
        {
            app.fallback(embedded_ui)
        }
    }

    pub async fn serve<F>(
        &self,
        listener: TcpListener,
        shutdown: F,
    ) -> Result<(), StudioServerError>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let serve_result = axum::serve(listener, self.router())
            .with_graceful_shutdown(shutdown)
            .await
            .map_err(|source| StudioServerError::Serve { source });
        let shutdown_result = self.environment_runtime.shutdown().await;
        let test_shutdown_result = self.test_run_runtime.shutdown().await;

        serve_result?;
        shutdown_result.map_err(|source| StudioServerError::EnvironmentShutdown { source })?;
        test_shutdown_result.map_err(|source| StudioServerError::TestRunShutdown { source })
    }
}

#[derive(Clone)]
pub(crate) struct StudioState {
    info: StudioInfo,
    contract_registry: ContractRegistryStore,
    api_calls: api_calls::ApiCallLog,
    environment_runtime: Arc<dyn EnvironmentRuntime>,
    test_run_runtime: Arc<dyn TestRunRuntime>,
    wallet_runtime: Arc<dyn WalletRuntime>,
    http_client: reqwest::Client,
    toncenter_api_keys: PublicToncenterApiKeys,
    testnet_faucet_url: reqwest::Url,
}

#[derive(Clone, Debug, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StudioInfo {
    pub protocol_version: u32,
    pub server_version: String,
    pub workspace: Option<WorkspaceInfo>,
}

#[derive(Clone, Debug, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wallet_names: Vec<String>,
    /// Suggested create-form selection; submitted environment accounts remain authoritative.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_startup_accounts: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum StudioServerError {
    #[error("Studio server stopped with an error")]
    Serve { source: io::Error },
    #[error("Studio environments failed to stop")]
    EnvironmentShutdown { source: EnvironmentRuntimeError },
    #[error("Studio test runs failed to stop")]
    TestRunShutdown { source: TestRunRuntimeError },
}

#[utoipa::path(
    get,
    path = "/api/v1/health",
    responses((status = 204, description = "Studio is ready")),
    tag = "system"
)]
async fn health() -> StatusCode {
    StatusCode::NO_CONTENT
}

#[utoipa::path(
    get,
    path = "/api/v1/info",
    responses((status = 200, description = "Studio server information", body = StudioInfo)),
    tag = "system"
)]
async fn info(State(state): State<StudioState>) -> Json<StudioInfo> {
    Json(state.info)
}

#[utoipa::path(
    get,
    path = "/api/v1/environments",
    responses(
        (status = 200, description = "Available environments", body = [StudioEnvironment]),
        (status = 500, description = "Failed to list environments", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn list_environments(
    State(state): State<StudioState>,
) -> Result<Json<Vec<StudioEnvironment>>, StudioApiError> {
    state
        .environment_runtime
        .list()
        .await
        .map(|environments| Json(environments.into_iter().map(public_environment).collect()))
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments",
    request_body = CreateEnvironmentRequest,
    responses(
        (status = 201, description = "Environment created", body = StudioEnvironment),
        (status = 400, description = "Invalid environment configuration", body = StudioApiErrorBody),
        (status = 409, description = "Environment conflicts with existing state", body = StudioApiErrorBody),
        (status = 500, description = "Failed to create the environment", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn create_environment(
    State(state): State<StudioState>,
    Json(mut request): Json<CreateEnvironmentRequest>,
) -> Result<(StatusCode, Json<StudioEnvironment>), StudioApiError> {
    resolve_full_ton_account_imports(&state, &mut request).await?;
    state
        .environment_runtime
        .create(request)
        .await
        .map(|environment| (StatusCode::CREATED, Json(public_environment(environment))))
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/nodes",
    params(("environment_id" = String, Path, description = "Studio environment identifier")),
    request_body = CreateFullTonNodeRequest,
    responses(
        (status = 201, description = "Node joined the full TON network", body = StudioEnvironment),
        (status = 400, description = "Invalid node configuration", body = StudioApiErrorBody),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Environment cannot accept a node", body = StudioApiErrorBody),
        (status = 500, description = "Node startup failed", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn add_full_ton_node(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Json(request): Json<CreateFullTonNodeRequest>,
) -> Result<(StatusCode, Json<StudioEnvironment>), StudioApiError> {
    state
        .environment_runtime
        .add_full_ton_node(&environment_id, request)
        .await
        .map(|environment| (StatusCode::CREATED, Json(public_environment(environment))))
        .map_err(StudioApiError)
}

#[utoipa::path(
    delete,
    path = "/api/v1/environments/{environment_id}/nodes/{node_id}",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("node_id" = String, Path, description = "Managed node ID"),
        RemoveFullTonNodeRequest
    ),
    responses(
        (status = 200, description = "Node removed", body = StudioEnvironment),
        (status = 400, description = "Node is not managed by the environment", body = StudioApiErrorBody),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Node cannot be removed safely", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn remove_full_ton_node(
    State(state): State<StudioState>,
    AxumPath((environment_id, node_id)): AxumPath<(String, String)>,
    Query(request): Query<RemoveFullTonNodeRequest>,
) -> Result<Json<StudioEnvironment>, StudioApiError> {
    state
        .environment_runtime
        .remove_full_ton_node(&environment_id, &node_id, request)
        .await
        .map(public_environment)
        .map(Json)
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/nodes/{node_id}/leave-validation",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("node_id" = String, Path, description = "Managed full node ID")
    ),
    responses(
        (status = 202, description = "Future election participation disabled", body = StudioEnvironment),
        (status = 400, description = "Node is not managed by the environment", body = StudioApiErrorBody),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Validation cannot be changed", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn leave_full_ton_validation(
    State(state): State<StudioState>,
    AxumPath((environment_id, node_id)): AxumPath<(String, String)>,
) -> Result<(StatusCode, Json<StudioEnvironment>), StudioApiError> {
    state
        .environment_runtime
        .leave_full_ton_validation(&environment_id, &node_id)
        .await
        .map(|environment| (StatusCode::ACCEPTED, Json(public_environment(environment))))
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/nodes/{node_id}/enter-validation",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("node_id" = String, Path, description = "Managed validator node ID")
    ),
    responses(
        (status = 202, description = "Future election participation enabled", body = StudioEnvironment),
        (status = 400, description = "Node is not a managed validator", body = StudioApiErrorBody),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Validation cannot be changed", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn enter_full_ton_validation(
    State(state): State<StudioState>,
    AxumPath((environment_id, node_id)): AxumPath<(String, String)>,
) -> Result<(StatusCode, Json<StudioEnvironment>), StudioApiError> {
    state
        .environment_runtime
        .enter_full_ton_validation(&environment_id, &node_id)
        .await
        .map(|environment| (StatusCode::ACCEPTED, Json(public_environment(environment))))
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/nodes/{node_id}/start",
    params(("environment_id" = String, Path), ("node_id" = String, Path)),
    responses(
        (status = 200, description = "Node started with its existing state", body = StudioEnvironment),
        (status = 409, description = "Network cannot start the node", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn start_full_ton_node(
    State(state): State<StudioState>,
    AxumPath((environment_id, node_id)): AxumPath<(String, String)>,
) -> Result<Json<StudioEnvironment>, StudioApiError> {
    state
        .environment_runtime
        .set_full_ton_node_running(&environment_id, &node_id, true)
        .await
        .map(public_environment)
        .map(Json)
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/nodes/{node_id}/stop",
    params(("environment_id" = String, Path), ("node_id" = String, Path)),
    responses(
        (status = 200, description = "Node stopped with its state preserved", body = StudioEnvironment),
        (status = 409, description = "Network cannot stop the node", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn stop_full_ton_node(
    State(state): State<StudioState>,
    AxumPath((environment_id, node_id)): AxumPath<(String, String)>,
) -> Result<Json<StudioEnvironment>, StudioApiError> {
    state
        .environment_runtime
        .set_full_ton_node_running(&environment_id, &node_id, false)
        .await
        .map(public_environment)
        .map(Json)
        .map_err(StudioApiError)
}

async fn resolve_full_ton_account_imports(
    state: &StudioState,
    request: &mut CreateEnvironmentRequest,
) -> Result<(), StudioApiError> {
    let CreateEnvironmentConfig::FullTonNetwork {
        genesis_toml,
        block_time_ms,
        election_time_seconds,
        imported_accounts,
        accounts,
        startup_wallets,
        ..
    } = &mut request.config
    else {
        return Ok(());
    };

    let genesis = genesis::validate(
        genesis_toml.as_deref().unwrap_or_default(),
        *block_time_ms,
        *election_time_seconds,
    )?;

    // Resolve wallet names before remote imports or Docker work so an invalid
    // project wallet cannot leave a partially created environment behind.
    *startup_wallets = state
        .wallet_runtime
        .prepare_localnet_accounts(accounts.clone(), genesis.global_id)
        .await
        .map_err(|error| {
            StudioApiError(EnvironmentRuntimeError::InvalidRequest {
                code: "startup_wallet_invalid",
                message: error.to_string(),
            })
        })?;
    *accounts = startup_wallets
        .iter()
        .map(|wallet| wallet.name.clone())
        .collect();

    resolve_account_imports(state, imported_accounts).await
}

// Studio renders imported and deployed accounts as bounceable testnet addresses.
fn display_account_address(address: &StdAddr) -> String {
    DisplayBase64StdAddr {
        addr: address,
        flags: Base64StdAddrFlags {
            testnet: true,
            bounceable: true,
            base64_url: true,
        },
    }
    .to_string()
}

fn normalize_account_imports(
    imported_accounts: &mut [FullTonAccountImport],
) -> Result<(), StudioApiError> {
    let mut addresses = BTreeSet::new();
    for account in imported_accounts {
        let source_environment_id = account.source_environment_id.trim().to_owned();
        account.source_environment_id = source_environment_id;
        account.name = account
            .name
            .take()
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        if account.source_environment_id.is_empty() {
            return Err(StudioApiError(EnvironmentRuntimeError::InvalidRequest {
                code: "full_ton_import_source_required",
                message: "An import source environment is required".to_owned(),
            }));
        }

        let (address, _) = StdAddr::from_str_ext(account.address.trim(), StdAddrFormat::any())
            .map_err(|_| {
                StudioApiError(EnvironmentRuntimeError::InvalidRequest {
                    code: "full_ton_import_address_invalid",
                    message: format!("Invalid TON address {}", account.address),
                })
            })?;
        let canonical_address = address.to_string();
        if !addresses.insert(canonical_address.clone()) {
            return Err(StudioApiError(EnvironmentRuntimeError::InvalidRequest {
                code: "full_ton_import_address_duplicate",
                message: format!("Account {canonical_address} was selected more than once"),
            }));
        }
        account.address = display_account_address(&address);
    }
    Ok(())
}

async fn resolve_account_imports(
    state: &StudioState,
    accounts: &mut [FullTonAccountImport],
) -> Result<(), StudioApiError> {
    normalize_account_imports(accounts)?;
    for account in accounts {
        let canonical_address = StdAddr::from_str_ext(&account.address, StdAddrFormat::any())
            .map_err(|error| {
                StudioApiError(EnvironmentRuntimeError::InvalidRequest {
                    code: "full_ton_import_address_invalid",
                    message: error.to_string(),
                })
            })?
            .0
            .to_string();
        let source = state
            .environment_runtime
            .get(&account.source_environment_id)
            .await
            .map_err(StudioApiError)?;
        if source.status != EnvironmentStatus::Running {
            return Err(StudioApiError(EnvironmentRuntimeError::Conflict {
                code: "full_ton_import_source_not_running",
                message: format!("{} must be running to import contracts", source.name),
            }));
        }
        account.shard_account_boc_hex =
            Some(fetch_shard_account_boc_hex(state, &source, &canonical_address).await?);
    }
    Ok(())
}

#[derive(Deserialize)]
struct ShardAccountCellResponse {
    ok: bool,
    result: Option<ShardAccountCell>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct ShardAccountCell {
    bytes: String,
}

async fn fetch_shard_account_boc_hex(
    state: &StudioState,
    source: &StudioEnvironment,
    address: &str,
) -> Result<String, StudioApiError> {
    let mut url = reqwest::Url::parse(&environment_upstream_url(
        source,
        "/api/v2/getShardAccountCell",
    )?)
    .map_err(|error| {
        StudioApiError(EnvironmentRuntimeError::Internal {
            code: "full_ton_import_source_invalid",
            message: format!("{} has an invalid V2 API endpoint: {error}", source.name),
        })
    })?;
    url.query_pairs_mut().append_pair("address", address);
    let response = apply_environment_upstream_auth(
        state.http_client.get(url),
        source,
        state.toncenter_api_keys.for_environment(source),
    )
    .send()
    .await
    .map_err(|error| {
        StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "full_ton_import_failed",
            message: format!("Failed to load {address} from {}: {error}", source.name),
        })
    })?;
    let status = response.status();
    let body = response.text().await.map_err(|error| {
        StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "full_ton_import_failed",
            message: format!("Failed to read {address} from {}: {error}", source.name),
        })
    })?;
    if !status.is_success() {
        return Err(StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "full_ton_import_failed",
            message: format!(
                "Failed to load {address} from {}: upstream returned {status}",
                source.name
            ),
        }));
    }

    let payload = serde_json::from_str::<ShardAccountCellResponse>(&body).map_err(|error| {
        StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "full_ton_import_failed",
            message: format!(
                "Failed to parse {address} from {} as a shard account: {error}",
                source.name
            ),
        })
    })?;
    if !payload.ok {
        return Err(StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "full_ton_import_failed",
            message: payload
                .error
                .unwrap_or_else(|| format!("{} could not export account {address}", source.name)),
        }));
    }
    let bytes = payload.result.ok_or_else(|| {
        StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "full_ton_import_failed",
            message: format!("{} returned no state for {address}", source.name),
        })
    })?;
    let boc = base64::engine::general_purpose::STANDARD
        .decode(bytes.bytes)
        .map_err(|error| {
            StudioApiError(EnvironmentRuntimeError::Conflict {
                code: "full_ton_import_failed",
                message: format!("{} returned an invalid account BoC: {error}", source.name),
            })
        })?;
    Ok(hex::encode(boc))
}

#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}",
    params(("environment_id" = String, Path, description = "Environment ID")),
    responses(
        (status = 200, description = "Environment details", body = StudioEnvironment),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 500, description = "Failed to read the environment", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn get_environment(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
) -> Result<Json<StudioEnvironment>, StudioApiError> {
    state
        .environment_runtime
        .get(&environment_id)
        .await
        .map(|environment| Json(public_environment(environment)))
        .map_err(StudioApiError)
}

#[utoipa::path(
    patch,
    path = "/api/v1/environments/{environment_id}",
    params(("environment_id" = String, Path, description = "Environment ID")),
    request_body = UpdateEnvironmentRequest,
    responses(
        (status = 200, description = "Environment updated", body = StudioEnvironment),
        (status = 400, description = "Invalid update", body = StudioApiErrorBody),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Environment cannot be updated in its current state", body = StudioApiErrorBody),
        (status = 500, description = "Failed to update the environment", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn update_environment(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Json(request): Json<UpdateEnvironmentRequest>,
) -> Result<Json<StudioEnvironment>, StudioApiError> {
    state
        .environment_runtime
        .update(&environment_id, request)
        .await
        .map(|environment| Json(public_environment(environment)))
        .map_err(StudioApiError)
}

#[utoipa::path(
    delete,
    path = "/api/v1/environments/{environment_id}",
    params(("environment_id" = String, Path, description = "Environment ID")),
    responses(
        (status = 204, description = "Environment deleted"),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Environment cannot be deleted in its current state", body = StudioApiErrorBody),
        (status = 500, description = "Failed to delete the environment", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn delete_environment(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
) -> Result<StatusCode, StudioApiError> {
    state
        .environment_runtime
        .delete(&environment_id)
        .await
        .map_err(StudioApiError)?;
    state.api_calls.remove(&environment_id);
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/stop",
    params(("environment_id" = String, Path, description = "Environment ID")),
    responses(
        (status = 200, description = "Environment stopped", body = StudioEnvironment),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Environment cannot be stopped in its current state", body = StudioApiErrorBody),
        (status = 500, description = "Failed to stop the environment", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn stop_environment(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
) -> Result<Json<StudioEnvironment>, StudioApiError> {
    state
        .environment_runtime
        .stop(&environment_id)
        .await
        .map(|environment| Json(public_environment(environment)))
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/restart",
    params(("environment_id" = String, Path, description = "Environment ID")),
    responses(
        (status = 200, description = "Environment restarted", body = StudioEnvironment),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Environment cannot be restarted in its current state", body = StudioApiErrorBody),
        (status = 500, description = "Failed to restart the environment", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn restart_environment(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
) -> Result<Json<StudioEnvironment>, StudioApiError> {
    state
        .environment_runtime
        .restart(&environment_id)
        .await
        .map(|environment| Json(public_environment(environment)))
        .map_err(StudioApiError)
}

#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}/health",
    params(("environment_id" = String, Path, description = "Environment ID")),
    responses(
        (status = 200, description = "Live localnet health", body = acton_localnet::NetworkHealth),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Health diagnostics are unavailable", body = StudioApiErrorBody),
        (status = 500, description = "Failed to inspect environment health", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn get_environment_health(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
) -> Result<Json<acton_localnet::NetworkHealth>, StudioApiError> {
    state
        .environment_runtime
        .health(&environment_id)
        .await
        .map(Json)
        .map_err(StudioApiError)
}

#[derive(Deserialize)]
struct EnvironmentStartupQuery {
    tail: Option<usize>,
}

#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}/startup",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("tail" = Option<usize>, Query, description = "Maximum startup log lines to return")
    ),
    responses(
        (status = 200, description = "Live localnet startup progress and log tail", body = EnvironmentStartupState),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Startup diagnostics are unavailable", body = StudioApiErrorBody),
        (status = 500, description = "Failed to inspect environment startup", body = StudioApiErrorBody)
    ),
    tag = "environments"
)]
async fn get_environment_startup(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Query(query): Query<EnvironmentStartupQuery>,
) -> Result<Json<EnvironmentStartupState>, StudioApiError> {
    state
        .environment_runtime
        .startup_state(&environment_id, query.tail.unwrap_or(100).min(200))
        .await
        .map(|mut startup| {
            startup.logs = strip_terminal_escapes(&startup.logs);
            Json(startup)
        })
        .map_err(StudioApiError)
}

#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}/snapshots",
    params(("environment_id" = String, Path, description = "Environment ID")),
    responses(
        (status = 200, description = "Saved environment snapshots", body = [EnvironmentSnapshot]),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Snapshots are not available", body = StudioApiErrorBody),
        (status = 500, description = "Failed to list snapshots", body = StudioApiErrorBody)
    ),
    tag = "snapshots"
)]
async fn list_environment_snapshots(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
) -> Result<Json<Vec<EnvironmentSnapshot>>, StudioApiError> {
    state
        .environment_runtime
        .list_snapshots(&environment_id)
        .await
        .map(Json)
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/snapshots/import",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("name" = Option<String>, Query, description = "Snapshot display name")
    ),
    request_body(content = String, content_type = "application/json"),
    responses(
        (status = 201, description = "Snapshot imported without restoring state", body = EnvironmentSnapshot),
        (status = 409, description = "Snapshot import is unavailable", body = StudioApiErrorBody),
        (status = 500, description = "Snapshot could not be imported", body = StudioApiErrorBody)
    ),
    tag = "snapshots"
)]
async fn import_environment_snapshot(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Query(request): Query<CreateEnvironmentSnapshotRequest>,
    body: axum::body::Bytes,
) -> Result<(StatusCode, Json<EnvironmentSnapshot>), StudioApiError> {
    state
        .environment_runtime
        .import_snapshot(&environment_id, request.name, body.to_vec())
        .await
        .map(|snapshot| (StatusCode::CREATED, Json(snapshot)))
        .map_err(StudioApiError)
}

#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}/snapshots/{snapshot_id}/download",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("snapshot_id" = String, Path, description = "Snapshot ID")
    ),
    responses(
        (status = 200, description = "Saved JSON snapshot", content_type = "application/json", body = String),
        (status = 409, description = "Snapshot export is unavailable", body = StudioApiErrorBody),
        (status = 500, description = "Snapshot could not be exported", body = StudioApiErrorBody)
    ),
    tag = "snapshots"
)]
async fn export_environment_snapshot(
    State(state): State<StudioState>,
    AxumPath((environment_id, snapshot_id)): AxumPath<(String, String)>,
) -> Result<Response, StudioApiError> {
    let json = state
        .environment_runtime
        .export_snapshot(&environment_id, &snapshot_id)
        .await
        .map_err(StudioApiError)?;

    Ok((
        [
            (CONTENT_TYPE, "application/json"),
            (CONTENT_DISPOSITION, "attachment; filename=snapshot.json"),
        ],
        json,
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/snapshots",
    params(("environment_id" = String, Path, description = "Environment ID")),
    request_body = CreateEnvironmentSnapshotRequest,
    responses(
        (status = 202, description = "Snapshot creation started", body = EnvironmentSnapshotOperation),
        (status = 400, description = "Invalid snapshot name", body = StudioApiErrorBody),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "A conflicting operation is running", body = StudioApiErrorBody),
        (status = 500, description = "Failed to start snapshot creation", body = StudioApiErrorBody)
    ),
    tag = "snapshots"
)]
async fn create_environment_snapshot(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Json(request): Json<CreateEnvironmentSnapshotRequest>,
) -> Result<(StatusCode, Json<EnvironmentSnapshotOperation>), StudioApiError> {
    state
        .environment_runtime
        .create_snapshot(&environment_id, request)
        .await
        .map(|operation| (StatusCode::ACCEPTED, Json(operation)))
        .map_err(StudioApiError)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/snapshots/{snapshot_id}/restore",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("snapshot_id" = String, Path, description = "Snapshot ID")
    ),
    responses(
        (status = 202, description = "Snapshot restore started", body = EnvironmentSnapshotOperation),
        (status = 400, description = "Invalid snapshot ID", body = StudioApiErrorBody),
        (status = 404, description = "Environment or snapshot not found", body = StudioApiErrorBody),
        (status = 409, description = "A conflicting operation is running", body = StudioApiErrorBody),
        (status = 500, description = "Failed to start snapshot restore", body = StudioApiErrorBody)
    ),
    tag = "snapshots"
)]
async fn restore_environment_snapshot(
    State(state): State<StudioState>,
    AxumPath((environment_id, snapshot_id)): AxumPath<(String, String)>,
) -> Result<(StatusCode, Json<EnvironmentSnapshotOperation>), StudioApiError> {
    state
        .environment_runtime
        .restore_snapshot(&environment_id, &snapshot_id)
        .await
        .map(|operation| (StatusCode::ACCEPTED, Json(operation)))
        .map_err(StudioApiError)
}

#[utoipa::path(
    delete,
    path = "/api/v1/environments/{environment_id}/snapshots/{snapshot_id}",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("snapshot_id" = String, Path, description = "Snapshot ID")
    ),
    responses(
        (status = 204, description = "Snapshot deleted"),
        (status = 400, description = "Invalid snapshot ID", body = StudioApiErrorBody),
        (status = 404, description = "Environment or snapshot not found", body = StudioApiErrorBody),
        (status = 409, description = "A conflicting operation is running", body = StudioApiErrorBody),
        (status = 500, description = "Failed to delete snapshot", body = StudioApiErrorBody)
    ),
    tag = "snapshots"
)]
async fn delete_environment_snapshot(
    State(state): State<StudioState>,
    AxumPath((environment_id, snapshot_id)): AxumPath<(String, String)>,
) -> Result<StatusCode, StudioApiError> {
    state
        .environment_runtime
        .delete_snapshot(&environment_id, &snapshot_id)
        .await
        .map_err(StudioApiError)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}/snapshot-operation",
    params(("environment_id" = String, Path, description = "Environment ID")),
    responses(
        (status = 200, description = "Latest snapshot operation", body = Option<EnvironmentSnapshotOperation>),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Snapshots are not available", body = StudioApiErrorBody),
        (status = 500, description = "Failed to read snapshot operation", body = StudioApiErrorBody)
    ),
    tag = "snapshots"
)]
async fn get_environment_snapshot_operation(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
) -> Result<Json<Option<EnvironmentSnapshotOperation>>, StudioApiError> {
    state
        .environment_runtime
        .snapshot_operation(&environment_id)
        .await
        .map(Json)
        .map_err(StudioApiError)
}

#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}/wallets",
    params(("environment_id" = String, Path, description = "Environment ID")),
    responses(
        (status = 200, description = "Environment wallets", body = [StudioWallet]),
        (status = 400, description = "Wallets are not available", body = StudioApiErrorBody),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 409, description = "Environment is not running", body = StudioApiErrorBody),
        (status = 500, description = "Failed to list wallets", body = StudioApiErrorBody)
    ),
    tag = "wallets"
)]
async fn list_wallets(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
) -> Result<Json<Vec<StudioWallet>>, WalletApiError> {
    let environment = wallet_environment(&state, &environment_id).await?;
    state
        .wallet_runtime
        .list(&environment)
        .await
        .map(Json)
        .map_err(WalletApiError::Wallet)
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/wallets/{wallet_name}/sign",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("wallet_name" = String, Path, description = "Wallet name")
    ),
    request_body = SignWalletRequest,
    responses(
        (status = 200, description = "Signature", body = SignWalletResponse),
        (status = 400, description = "Invalid signing request", body = StudioApiErrorBody),
        (status = 404, description = "Environment or wallet not found", body = StudioApiErrorBody),
        (status = 409, description = "Environment is not running", body = StudioApiErrorBody),
        (status = 500, description = "Failed to sign the payload", body = StudioApiErrorBody)
    ),
    tag = "wallets"
)]
async fn sign_wallet(
    State(state): State<StudioState>,
    AxumPath((environment_id, wallet_name)): AxumPath<(String, String)>,
    Json(request): Json<SignWalletRequest>,
) -> Result<Json<SignWalletResponse>, WalletApiError> {
    const MAX_SIGNING_PAYLOAD_BYTES: usize = 64 * 1024;

    let environment = wallet_environment(&state, &environment_id).await?;
    let bytes = request.bytes.strip_prefix("0x").ok_or_else(|| {
        WalletApiError::Wallet(WalletRuntimeError::InvalidRequest {
            code: "wallet_signing_payload_invalid",
            message: "Signing bytes must be a 0x-prefixed hexadecimal string".to_owned(),
        })
    })?;
    let bytes = hex::decode(bytes).map_err(|error| {
        WalletApiError::Wallet(WalletRuntimeError::InvalidRequest {
            code: "wallet_signing_payload_invalid",
            message: format!("Signing bytes are not valid hexadecimal: {error}"),
        })
    })?;
    if bytes.len() > MAX_SIGNING_PAYLOAD_BYTES {
        return Err(WalletApiError::Wallet(WalletRuntimeError::InvalidRequest {
            code: "wallet_signing_payload_too_large",
            message: format!("Signing payload exceeds the {MAX_SIGNING_PAYLOAD_BYTES} byte limit"),
        }));
    }

    state
        .wallet_runtime
        .sign(&environment, &wallet_name, bytes)
        .await
        .map(|signature| {
            Json(SignWalletResponse {
                signature: format!("0x{}", hex::encode(signature)),
            })
        })
        .map_err(WalletApiError::Wallet)
}

#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}/api-calls",
    params(
        ("environment_id" = String, Path, description = "Environment ID"),
        ("limit" = Option<usize>, Query, description = "Maximum number of retained calls to return")
    ),
    responses(
        (status = 200, description = "API calls observed through the Studio environment proxy", body = ApiCallLogSnapshot),
        (status = 404, description = "Environment not found", body = StudioApiErrorBody),
        (status = 500, description = "Failed to read the environment", body = StudioApiErrorBody)
    ),
    tag = "environment RPC"
)]
async fn get_environment_api_calls(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Query(query): Query<api_calls::GetApiCallsQuery>,
) -> Result<Json<ApiCallLogSnapshot>, StudioApiError> {
    state
        .environment_runtime
        .get(&environment_id)
        .await
        .map_err(StudioApiError)?;
    Ok(Json(state.api_calls.snapshot(&environment_id, query.limit)))
}

async fn wallet_environment(
    state: &StudioState,
    environment_id: &str,
) -> Result<StudioEnvironment, WalletApiError> {
    let environment = state
        .environment_runtime
        .get(environment_id)
        .await
        .map_err(WalletApiError::Environment)?;
    if environment.status != EnvironmentStatus::Running {
        return Err(WalletApiError::Environment(
            EnvironmentRuntimeError::Conflict {
                code: "environment_not_running",
                message: format!("Environment {} is not running", environment.name),
            },
        ));
    }
    if !environment
        .capabilities
        .contains(&EnvironmentCapability::Wallets)
    {
        return Err(WalletApiError::Wallet(WalletRuntimeError::InvalidRequest {
            code: "environment_wallets_unavailable",
            message: format!("Wallets are not available in {}", environment.name),
        }));
    }
    Ok(environment)
}

fn public_environment(mut environment: StudioEnvironment) -> StudioEnvironment {
    if let Some(error) = environment.error.as_mut() {
        *error = strip_terminal_escapes(error);
    }

    let environment_root = format!(
        "{STUDIO_ENVIRONMENTS_PATH}/{}",
        urlencoding::encode(&environment.id)
    );
    let proxy_root = format!("{environment_root}/rpc");
    environment.rpc_url.clone_from(&proxy_root);
    environment.endpoints = EnvironmentEndpoints {
        api_v2: environment
            .runtime_endpoints
            .api_v2
            .as_ref()
            .map(|_| format!("{proxy_root}/api/v2")),
        api_v3: environment
            .runtime_endpoints
            .api_v3
            .as_ref()
            .map(|_| format!("{proxy_root}/api/v3")),
        config: environment
            .runtime_endpoints
            .config
            .as_ref()
            .map(|_| format!("{proxy_root}/config")),
        control: (environment
            .capabilities
            .contains(&EnvironmentCapability::ControlApi)
            && environment.runtime_endpoints.control.is_some())
        .then_some(proxy_root),
        observability: (environment
            .capabilities
            .contains(&EnvironmentCapability::Observability)
            && environment.runtime_endpoints.observability.is_some())
        .then(|| format!("{environment_root}/observability")),
    };
    environment
}

/// Removes terminal control sequences before process output crosses the browser API boundary.
/// Durable localnet logs remain untouched so command-line diagnostics keep their original bytes.
fn strip_terminal_escapes(text: &str) -> String {
    strip_ansi_escapes::strip_str(text)
}

#[cfg(test)]
mod terminal_output_tests {
    use expect_test::expect;

    use super::{public_environment, strip_terminal_escapes};
    use crate::{
        EnvironmentConfig, EnvironmentEndpoints, EnvironmentStatus, PublicTonNetwork,
        StudioEnvironment,
    };

    #[test]
    fn strips_terminal_escapes_from_container_output() {
        let actual = [
            "\u{1b}[1;36mworker output\u{1b}[0m",
            "\u{1b}[32m INFO\u{1b}[0m \u{1b}[3moperation\u{1b}[0m=\"start\"",
        ]
        .map(strip_terminal_escapes)
        .join("\n");

        expect![[r#"worker output
 INFO operation="start""#]]
        .assert_eq(&actual);
    }

    #[test]
    fn browser_environment_errors_are_plain_text() {
        let mut environment = StudioEnvironment::new(
            "failed-network",
            "Failed network",
            EnvironmentStatus::Failed,
            EnvironmentConfig::RemoteTonNetwork {
                network: PublicTonNetwork::Testnet,
            },
            EnvironmentEndpoints::default(),
        );
        environment.error = Some(
            "\u{1b}[31mDocker failed\u{1b}[0m\nContainer logs:\n\u{1b}[1;36mworker failed\u{1b}[0m"
                .to_owned(),
        );

        let error = public_environment(environment)
            .error
            .expect("failed environment should keep its diagnostic text");

        expect![[r"Docker failed
Container logs:
worker failed"]]
        .assert_eq(&error);
    }
}

/// Apply account edits through a coordinated hardfork.
/// Account edits contain a raw address and a type: balance (decimal nanotons),
/// code/data/replace (base64 `BoC`), freeze, uninit or delete. Reuse the UUID only
/// when retrying the same request. Poll GET for completion after this response.
#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/admin",
    tag = "Environments",
    params(("environment_id" = String, Path, description = "Environment id")),
    request_body = AdminRequest,
    responses(
        (status = 200, body = AdminOperation),
        (status = 409, body = StudioApiErrorBody)
    )
)]
async fn start_admin_operation(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Json(request): Json<AdminRequest>,
) -> Result<Json<AdminOperation>, StudioApiError> {
    Ok(Json(
        state
            .environment_runtime
            .start_admin(&environment_id, request)
            .await
            .map_err(StudioApiError)?,
    ))
}

/// Import accounts into the existing network through an administrative hardfork.
#[utoipa::path(
    post,
    path = "/api/v1/environments/{environment_id}/imports",
    tag = "Environments",
    params(("environment_id" = String, Path, description = "Environment id")),
    request_body = ImportAccountsRequest,
    responses((status = 200, body = AdminOperation), (status = 409, body = StudioApiErrorBody))
)]
async fn import_environment_accounts(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Json(mut request): Json<ImportAccountsRequest>,
) -> Result<Json<AdminOperation>, StudioApiError> {
    if uuid::Uuid::parse_str(&request.id).is_err()
        || request.accounts.is_empty()
        || request.accounts.len() > 100
    {
        return Err(StudioApiError(EnvironmentRuntimeError::InvalidRequest {
            code: "account_import_invalid",
            message: "Import requires a UUID and between 1 and 100 accounts".into(),
        }));
    }
    normalize_account_imports(&mut request.accounts)?;
    if request
        .accounts
        .iter()
        .any(|account| account.source_environment_id == environment_id)
    {
        return Err(StudioApiError(EnvironmentRuntimeError::InvalidRequest {
            code: "account_import_same_environment",
            message: "Choose a different environment as the import source".into(),
        }));
    }

    // Read a prepared request before touching the source. A retry must import the
    // originally selected state even if its source has changed or is now offline.
    if !state
        .environment_runtime
        .has_account_import(&environment_id, request.clone())
        .await
        .map_err(StudioApiError)?
    {
        resolve_account_imports(&state, &mut request.accounts).await?;
    }
    state
        .environment_runtime
        .import_accounts(&environment_id, request)
        .await
        .map(Json)
        .map_err(StudioApiError)
}

#[derive(Deserialize)]
struct AdminOperationQuery {
    id: Option<String>,
}

/// Read a durable administrative result, or the latest operation when no ID is given.
#[utoipa::path(
    get,
    path = "/api/v1/environments/{environment_id}/admin",
    tag = "Environments",
    params(
        ("environment_id" = String, Path, description = "Environment id"),
        ("id" = Option<String>, Query, description = "Read this operation without replaying it")
    ),
    responses(
        (status = 200, body = Option<AdminOperation>),
        (status = 404, body = StudioApiErrorBody)
    )
)]
async fn get_admin_operation(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    Query(query): Query<AdminOperationQuery>,
) -> Result<Json<Option<AdminOperation>>, StudioApiError> {
    Ok(Json(
        state
            .environment_runtime
            .admin_operation(&environment_id, query.id.as_deref())
            .await
            .map_err(StudioApiError)?,
    ))
}

async fn proxy_environment_rpc_root(
    State(state): State<StudioState>,
    AxumPath(environment_id): AxumPath<String>,
    request: Request,
) -> Response {
    proxy_environment_request_with_capture(state, environment_id, String::new(), request).await
}

async fn proxy_environment_rpc(
    State(state): State<StudioState>,
    AxumPath((environment_id, path)): AxumPath<(String, String)>,
    request: Request,
) -> Response {
    proxy_environment_request_with_capture(state, environment_id, path, request).await
}

async fn proxy_environment_observability(
    State(state): State<StudioState>,
    AxumPath((environment_id, path)): AxumPath<(String, String)>,
    request: Request,
) -> Response {
    let environment = match state.environment_runtime.get(&environment_id).await {
        Ok(environment) => environment,
        Err(error) => return StudioApiError(error).into_response(),
    };

    match proxy_observability_request(state, environment, path, request).await {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}

/// Proxies collector data through Studio so remote browsers never resolve a host-local endpoint.
async fn proxy_observability_request(
    state: StudioState,
    environment: StudioEnvironment,
    path: String,
    request: Request,
) -> Result<Response, StudioApiError> {
    if environment.status != EnvironmentStatus::Running {
        return Err(StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "environment_not_running",
            message: format!("Environment {} is not running", environment.name),
        }));
    }
    if !environment
        .capabilities
        .contains(&EnvironmentCapability::Observability)
    {
        return Err(StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "environment_observability_unavailable",
            message: "Observability is not available for this environment".to_owned(),
        }));
    }
    let base_url = environment
        .runtime_endpoints
        .observability
        .as_deref()
        .ok_or_else(|| {
            StudioApiError(EnvironmentRuntimeError::Conflict {
                code: "environment_observability_unavailable",
                message: "The observability collector is not running".to_owned(),
            })
        })?;
    let (parts, body) = request.into_parts();
    let mut upstream_url = format!("{}/{}", base_url.trim_end_matches('/'), path);
    if let Some(query) = parts.uri.query() {
        upstream_url.push('?');
        upstream_url.push_str(query);
    }
    let upstream_request = apply_upstream_headers(
        state.http_client.request(parts.method, upstream_url),
        &parts.headers,
        &environment,
        None,
    );
    let upstream_response = upstream_request
        .body(reqwest::Body::wrap_stream(body.into_data_stream()))
        .send()
        .await
        .map_err(proxy_error)?;
    let status = upstream_response.status();
    let headers = upstream_response.headers().clone();
    let mut response = Response::builder().status(status);
    for (name, value) in &headers {
        if should_forward_upstream_response_header(name, false) {
            response = response.header(name, value);
        }
    }
    response
        .body(Body::from_stream(upstream_response.bytes_stream()))
        .map_err(|error| {
            StudioApiError(EnvironmentRuntimeError::Internal {
                code: "environment_proxy_response_failed",
                message: format!("Failed to build the observability response: {error}"),
            })
        })
}

async fn proxy_environment_request_with_capture(
    state: StudioState,
    environment_id: String,
    path: String,
    request: Request,
) -> Response {
    let environment = match state.environment_runtime.get(&environment_id).await {
        Ok(environment) => environment,
        Err(error) => return StudioApiError(error).into_response(),
    };
    let (request, capture) = state
        .api_calls
        .capture(environment_id.clone(), path.clone(), request);
    let response = proxy_environment_request(state, environment, path, request)
        .await
        .into_response();
    capture.finish(response)
}

async fn proxy_environment_request(
    state: StudioState,
    environment: StudioEnvironment,
    path: String,
    request: Request,
) -> Result<Response, StudioApiError> {
    if environment.status != EnvironmentStatus::Running {
        return Err(StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "environment_not_running",
            message: format!("Environment {} is not running", environment.name),
        }));
    }

    let toncenter_api_key = state.toncenter_api_keys.for_environment(&environment);

    if contract_facade::handles(request.method(), &path) {
        return Ok(contract_facade::handle(
            &state.contract_registry,
            &state.http_client,
            &environment,
            toncenter_api_key,
            &path,
            request,
        )
        .await);
    }

    let submission_kind = deployment_submission_kind(request.method(), &path);
    let (parts, body) = request.into_parts();
    let (body, captured_submission_body) = if submission_kind.is_some() {
        let (body, capture) = capture_request_body(body);
        (body, Some(capture))
    } else {
        (reqwest::Body::wrap_stream(body.into_data_stream()), None)
    };
    // v3 returns a permanent, origin-relative redirect from its API root. Resolve that redirect
    // inside Studio so browsers never cache a route that drops the environment proxy prefix.
    let upstream_path = toncenter_upstream_path(&parts.method, &path);
    let mut upstream_url = environment_upstream_url(&environment, upstream_path)?;
    if let Some(query) = parts.uri.query() {
        upstream_url.push('?');
        upstream_url.push_str(query);
    }

    let is_public_toncenter = public_ton_network(&environment).is_some();
    let upstream_request = apply_upstream_headers(
        state.http_client.request(parts.method, upstream_url),
        &parts.headers,
        &environment,
        toncenter_api_key,
    );

    let upstream_response = upstream_request
        .body(body)
        .send()
        .await
        .map_err(proxy_error)?;
    let status = upstream_response.status();
    let headers = upstream_response.headers().clone();

    // The two TON Center versions expose different documentation frontends, but both embed
    // origin-relative URLs that must be adapted before their response reaches the browser.
    let rewrite_docs = is_toncenter_docs_response(&path, &headers);
    let rewrite_openapi = is_toncenter_openapi_response(&path, &headers);
    let rewrites_body = rewrite_docs || rewrite_openapi;
    let mut response = Response::builder().status(status);
    for (name, value) in &headers {
        // Rewritten HTML and JSON have a different byte length. Let Axum calculate it.
        let content_length_is_stale = rewrites_body && name == CONTENT_LENGTH;
        if !should_forward_upstream_response_header(name, is_public_toncenter)
            || content_length_is_stale
        {
            continue;
        }

        // Preserve the environment prefix for any documentation redirect not handled above.
        if name == LOCATION
            && let Some(location) = rewrite_toncenter_redirect_location(value, &environment.id)
        {
            response = response.header(name, location);
            continue;
        }

        response = response.header(name, value);
    }

    let response_body =
        if let (Some(kind), Some(capture)) = (submission_kind, captured_submission_body) {
            let bytes = upstream_response.bytes().await.map_err(proxy_error)?;
            let request_body = capture
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .body();
            if deployment_submission_accepted(status, &bytes)
                && let Some(request_body) = request_body
            {
                record_deployment_submission(
                    &state.contract_registry,
                    &environment.id,
                    kind,
                    parts.uri.query(),
                    &request_body,
                )
                .await;
            }
            Body::from(bytes)
        } else if rewrite_docs {
            // Documentation responses are small and must be buffered to rewrite embedded URLs.
            let bytes = upstream_response.bytes().await.map_err(proxy_error)?;
            Body::from(rewrite_toncenter_docs_html(&bytes, &environment.id, &path))
        } else if rewrite_openapi {
            // Swagger derives every Execute URL from the schema, so it needs a proxy-aware server.
            let bytes = upstream_response.bytes().await.map_err(proxy_error)?;
            Body::from(rewrite_toncenter_openapi_json(&bytes, &environment.id))
        } else {
            // Keep normal API calls streaming; only documentation responses need transformation.
            Body::from_stream(upstream_response.bytes_stream())
        };
    response.body(response_body).map_err(|error| {
        StudioApiError(EnvironmentRuntimeError::Internal {
            code: "environment_proxy_response_failed",
            message: format!("Failed to build the environment response: {error}"),
        })
    })
}

fn environment_upstream_url(
    environment: &StudioEnvironment,
    path: &str,
) -> Result<String, StudioApiError> {
    let path = path.trim_start_matches('/');
    let (endpoint, remaining_path) =
        if let Some(remaining_path) = endpoint_relative_path(path, "api/v2") {
            (
                environment.runtime_endpoints.api_v2.as_deref(),
                remaining_path,
            )
        } else if let Some(remaining_path) = endpoint_relative_path(path, "api/v3") {
            (
                environment.runtime_endpoints.api_v3.as_deref(),
                remaining_path,
            )
        } else if let Some(remaining_path) = endpoint_relative_path(path, "config") {
            (
                environment.runtime_endpoints.config.as_deref(),
                remaining_path,
            )
        } else {
            (environment.runtime_endpoints.control.as_deref(), path)
        };
    let Some(endpoint) = endpoint else {
        return Err(StudioApiError(EnvironmentRuntimeError::Conflict {
            code: "environment_endpoint_unavailable",
            message: format!("This endpoint is not available in {}", environment.name),
        }));
    };

    Ok(if remaining_path.is_empty() {
        endpoint.to_owned()
    } else {
        format!(
            "{}/{}",
            endpoint.trim_end_matches('/'),
            remaining_path.trim_start_matches('/')
        )
    })
}

fn endpoint_relative_path<'a>(path: &'a str, endpoint: &str) -> Option<&'a str> {
    if path == endpoint {
        return Some("");
    }
    path.strip_prefix(endpoint)
        .and_then(|remaining| remaining.strip_prefix('/'))
}

/// Identifies HTML served anywhere below either TON Center API root.
///
/// v2 serves HTML at `/api/v2`; v3 redirects to `/api/v3/index.html`. Checking the complete API
/// subtree covers both layouts without treating HTML returned by other Studio services as docs.
fn is_toncenter_docs_response(path: &str, headers: &HeaderMap) -> bool {
    let path = path.trim_start_matches('/');
    let is_api_path = endpoint_relative_path(path, "api/v2").is_some()
        || endpoint_relative_path(path, "api/v3").is_some();
    let is_html = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));

    is_api_path && is_html
}

/// Identifies the schema names used by both bundled TON Center documentation frontends.
fn is_toncenter_openapi_response(path: &str, headers: &HeaderMap) -> bool {
    let path = path.trim_start_matches('/');
    let is_api_path = endpoint_relative_path(path, "api/v2").is_some()
        || endpoint_relative_path(path, "api/v3").is_some();
    let is_schema = matches!(path.rsplit('/').next(), Some("openapi.json" | "doc.json"));
    let is_json = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"));

    is_api_path && is_schema && is_json
}

/// Reattaches an upstream root-relative TON Center redirect to its environment proxy.
///
/// Redirects outside `/api/v2` and `/api/v3` are left untouched because they may intentionally
/// target another service or an external authentication flow.
fn rewrite_toncenter_redirect_location(
    location: &HeaderValue,
    environment_id: &str,
) -> Option<HeaderValue> {
    let location = location.to_str().ok()?;
    let is_api_path = ["/api/v2", "/api/v3"].iter().any(|prefix| {
        location == *prefix
            || location
                .strip_prefix(prefix)
                .is_some_and(|path| path.starts_with('/'))
    });
    if !is_api_path {
        return None;
    }

    HeaderValue::from_str(&format!(
        "{STUDIO_ENVIRONMENTS_PATH}/{environment_id}/rpc{location}"
    ))
    .ok()
}

/// Selects the upstream v3 documentation file without exposing its permanent redirect to clients.
///
/// The public Studio URL remains the API root. Only the upstream request changes, which keeps the
/// endpoint useful as configuration while preventing browsers from caching v3's origin-relative
/// redirect outside the environment proxy.
fn toncenter_upstream_path<'a>(method: &axum::http::Method, path: &'a str) -> &'a str {
    if method == axum::http::Method::GET && path.trim_matches('/') == "api/v3" {
        "api/v3/index.html"
    } else {
        path
    }
}

/// Keeps schema requests inside the environment proxy when TON Center serves its Swagger UI.
///
/// TON Center uses root-relative schema URLs. Browsers otherwise resolve those URLs against
/// Studio itself and lose the environment identifier required to select the upstream network.
fn rewrite_toncenter_docs_html(body: &[u8], environment_id: &str, path: &str) -> Vec<u8> {
    let Ok(html) = std::str::from_utf8(body) else {
        return body.to_vec();
    };
    let proxy_root = format!("{STUDIO_ENVIRONMENTS_PATH}/{environment_id}/rpc");
    let mut rewritten = html.to_owned();

    // The v3 API root is served from its upstream index file without redirecting the browser.
    // An explicit base keeps relative scripts and styles under `/api/v3/` even though the visible
    // browser URL has no trailing slash. It also makes direct index-file navigation equivalent.
    let path = path.trim_start_matches('/');
    if let Some(version) = ["v2", "v3"]
        .into_iter()
        .find(|version| endpoint_relative_path(path, &format!("api/{version}")).is_some())
    {
        let base = format!("<head><base href=\"{proxy_root}/api/{version}/\">");
        rewritten = rewritten.replacen("<head>", &base, 1);
    }

    // Match only root-relative quoted URLs. Absolute upstream links must remain external.
    for version in ["v2", "v3"] {
        for quote in ['"', '\''] {
            let source = format!("{quote}/api/{version}/");
            let target = format!("{quote}{proxy_root}/api/{version}/");
            rewritten = rewritten.replace(&source, &target);
        }
    }

    rewritten.into_bytes()
}

/// Routes documentation requests through Studio instead of resolving API paths at its origin root.
///
/// TON Center v2 publishes `OpenAPI` 3, while v3 publishes Swagger 2. Both schemas define paths such
/// as `/api/v2/getMasterchainInfo` and need format-specific proxy metadata. Swagger 2 ignores the
/// `OpenAPI` `servers` field, so treating the documents alike silently sends v3 requests to Studio's
/// origin root.
fn rewrite_toncenter_openapi_json(body: &[u8], environment_id: &str) -> Vec<u8> {
    let Ok(mut document) = serde_json::from_slice::<serde_json::Value>(body) else {
        return body.to_vec();
    };
    let proxy_root = format!("{STUDIO_ENVIRONMENTS_PATH}/{environment_id}/rpc");

    if document.get("swagger").and_then(|value| value.as_str()) == Some("2.0") {
        // With no host or schemes Swagger UI inherits Studio's current origin and protocol, then
        // prefixes every v3 operation with the environment-specific base path.
        if let Some(document) = document.as_object_mut() {
            document.remove("host");
            document.remove("schemes");
            document.insert("basePath".to_owned(), proxy_root.into());
        }
    } else {
        document["servers"] = serde_json::json!([{ "url": proxy_root }]);
    }

    serde_json::to_vec(&document).unwrap_or_else(|_| body.to_vec())
}

fn is_hop_by_hop_header(name: &HeaderName) -> bool {
    matches!(
        name.as_str(),
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
    )
}

fn public_ton_network(environment: &StudioEnvironment) -> Option<PublicTonNetwork> {
    if environment.lifecycle != EnvironmentLifecycle::External {
        return None;
    }
    match &environment.config {
        EnvironmentConfig::RemoteTonNetwork { network } => Some(*network),
        EnvironmentConfig::ActonSimulatedLocalnet { .. }
        | EnvironmentConfig::FullTonNetwork { .. }
        | EnvironmentConfig::AttachedTonNetwork { .. } => None,
    }
}

fn is_safe_external_request_header(name: &HeaderName) -> bool {
    matches!(
        name.as_str(),
        "accept"
            | "cache-control"
            | "content-encoding"
            | "content-length"
            | "content-type"
            | "if-match"
            | "if-modified-since"
            | "if-none-match"
            | "if-range"
            | "if-unmodified-since"
            | "pragma"
            | "range"
            | "user-agent"
    )
}

fn should_forward_upstream_request_header(name: &HeaderName, is_public_toncenter: bool) -> bool {
    if is_public_toncenter {
        return is_safe_external_request_header(name);
    }
    !is_hop_by_hop_header(name)
        && name != axum::http::header::HOST
        && name != axum::http::header::ACCEPT_ENCODING
        && name.as_str() != api_calls::REQUEST_SOURCE_HEADER
}

fn should_forward_upstream_response_header(name: &HeaderName, is_public_toncenter: bool) -> bool {
    !(is_hop_by_hop_header(name)
        || is_public_toncenter && matches!(name.as_str(), TONCENTER_API_KEY_HEADER | "set-cookie"))
}

pub(crate) fn apply_environment_upstream_auth(
    mut request: reqwest::RequestBuilder,
    environment: &StudioEnvironment,
    toncenter_api_key: Option<&HeaderValue>,
) -> reqwest::RequestBuilder {
    if public_ton_network(environment).is_some()
        && let Some(api_key) = toncenter_api_key
    {
        request = request.header(TONCENTER_API_KEY_HEADER, api_key);
    }
    request
}

fn apply_upstream_headers(
    mut request: reqwest::RequestBuilder,
    headers: &HeaderMap,
    environment: &StudioEnvironment,
    toncenter_api_key: Option<&HeaderValue>,
) -> reqwest::RequestBuilder {
    let is_public_toncenter = public_ton_network(environment).is_some();
    for (name, value) in headers {
        if should_forward_upstream_request_header(name, is_public_toncenter) {
            request = request.header(name, value);
        }
    }
    apply_environment_upstream_auth(request, environment, toncenter_api_key)
}

fn sensitive_header_value(value: &str) -> Option<HeaderValue> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let mut value = HeaderValue::from_str(value).ok()?;
    value.set_sensitive(true);
    Some(value)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DeploymentSubmissionKind {
    Direct,
    JsonRpc,
}

fn deployment_submission_kind(
    method: &axum::http::Method,
    path: &str,
) -> Option<DeploymentSubmissionKind> {
    if method != axum::http::Method::POST {
        return None;
    }
    match path.trim_matches('/') {
        "api/v2/sendBoc"
        | "api/v2/sendBocReturnHash"
        | "api/v3/message"
        | "acton_sendInternalMessage" => Some(DeploymentSubmissionKind::Direct),
        "api/v2" | "api/v2/jsonRPC" | "api/v2/v2/jsonRPC" => {
            Some(DeploymentSubmissionKind::JsonRpc)
        }
        _ => None,
    }
}

#[derive(Debug, Default)]
struct CapturedSubmissionBody {
    bytes: Vec<u8>,
    overflowed: bool,
}

impl CapturedSubmissionBody {
    fn extend(&mut self, bytes: &[u8]) {
        if self.overflowed {
            return;
        }
        if bytes.len() > MAX_DEPLOYMENT_SUBMISSION_BODY_BYTES.saturating_sub(self.bytes.len()) {
            self.bytes.clear();
            self.overflowed = true;
            return;
        }
        self.bytes.extend_from_slice(bytes);
    }

    fn body(&self) -> Option<Vec<u8>> {
        (!self.overflowed).then(|| self.bytes.clone())
    }
}

type SharedSubmissionBody = Arc<StdMutex<CapturedSubmissionBody>>;

fn capture_request_body(body: Body) -> (reqwest::Body, SharedSubmissionBody) {
    let capture = Arc::new(StdMutex::new(CapturedSubmissionBody::default()));
    let stream_capture = Arc::clone(&capture);
    let stream = body.into_data_stream().map(move |chunk| {
        if let Ok(bytes) = &chunk {
            stream_capture
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .extend(bytes);
        }
        chunk
    });
    (reqwest::Body::wrap_stream(stream), capture)
}

fn deployment_submission_accepted(status: StatusCode, body: &[u8]) -> bool {
    if !status.is_success() {
        return false;
    }
    let Ok(serde_json::Value::Object(response)) = serde_json::from_slice::<serde_json::Value>(body)
    else {
        return false;
    };
    !matches!(response.get("ok"), Some(serde_json::Value::Bool(false)))
        && response.get("error").is_none_or(serde_json::Value::is_null)
}

fn deployment_submission_boc(
    kind: DeploymentSubmissionKind,
    query: Option<&str>,
    body: &[u8],
) -> Option<String> {
    match kind {
        DeploymentSubmissionKind::Direct => json_boc(body)
            .or_else(|| form_boc(body))
            .or_else(|| query.and_then(|query| form_boc(query.as_bytes()))),
        DeploymentSubmissionKind::JsonRpc => {
            let value = serde_json::from_slice::<serde_json::Value>(body).ok()?;
            let method = value.get("method")?.as_str()?;
            if !matches!(method, "sendBoc" | "sendBocReturnHash") {
                return None;
            }
            value.get("params")?.get("boc")?.as_str().map(str::to_owned)
        }
    }
}

fn json_boc(body: &[u8]) -> Option<String> {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()?
        .get("boc")?
        .as_str()
        .map(str::to_owned)
}

fn form_boc(encoded: &[u8]) -> Option<String> {
    url::form_urlencoded::parse(encoded)
        .find_map(|(name, value)| (name == "boc").then(|| value.into_owned()))
}

async fn record_deployment_submission(
    store: &ContractRegistryStore,
    environment_id: &str,
    kind: DeploymentSubmissionKind,
    query: Option<&str>,
    body: &[u8],
) {
    let Some(boc) = deployment_submission_boc(kind, query, body) else {
        return;
    };
    let candidates = match ton_api::extract_deployment_candidates(&boc) {
        Ok(candidates) => candidates,
        Err(error) => {
            tracing::debug!(
                environment_id,
                error = %error,
                "Ignored an invalid deployment submission observed through Studio RPC"
            );
            return;
        }
    };
    let candidates = candidates
        .into_iter()
        .filter_map(|candidate| {
            let (address, _) =
                StdAddr::from_str_ext(&candidate.address, StdAddrFormat::any()).ok()?;
            Some(contract_registry::DeploymentCandidateRegistration {
                canonical_address: address.to_string(),
                display_address: display_account_address(&address),
                code_hash: candidate.code_hash,
            })
        })
        .collect();
    if let Err(error) = store
        .record_deployment_candidates(environment_id, candidates)
        .await
    {
        tracing::warn!(
            environment_id,
            error = %error,
            "Failed to persist deployment candidates observed through Studio RPC"
        );
    }
}

fn proxy_error(error: reqwest::Error) -> StudioApiError {
    StudioApiError(EnvironmentRuntimeError::Internal {
        code: "environment_proxy_failed",
        message: format!("Failed to reach the virtual environment: {error}"),
    })
}

async fn api_not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

struct StudioApiError(EnvironmentRuntimeError);

enum WalletApiError {
    Environment(EnvironmentRuntimeError),
    Wallet(WalletRuntimeError),
}

#[derive(Serialize, utoipa::ToSchema)]
struct StudioApiErrorBody {
    pub(crate) error: StudioApiErrorDetails,
}

#[derive(Serialize, utoipa::ToSchema)]
struct StudioApiErrorDetails {
    pub(crate) code: &'static str,
    pub(crate) message: String,
}

impl IntoResponse for StudioApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            EnvironmentRuntimeError::InvalidRequest { .. } => StatusCode::BAD_REQUEST,
            EnvironmentRuntimeError::Conflict { .. } => StatusCode::CONFLICT,
            EnvironmentRuntimeError::NotFound { .. } => StatusCode::NOT_FOUND,
            EnvironmentRuntimeError::Internal { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let code = match &self.0 {
            EnvironmentRuntimeError::InvalidRequest { code, .. }
            | EnvironmentRuntimeError::Conflict { code, .. }
            | EnvironmentRuntimeError::Internal { code, .. } => *code,
            EnvironmentRuntimeError::NotFound { .. } => "environment_not_found",
        };
        (
            status,
            Json(StudioApiErrorBody {
                error: StudioApiErrorDetails {
                    code,
                    message: strip_terminal_escapes(&self.0.to_string()),
                },
            }),
        )
            .into_response()
    }
}

impl IntoResponse for WalletApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::Environment(error) => {
                let status = match &error {
                    EnvironmentRuntimeError::InvalidRequest { .. } => StatusCode::BAD_REQUEST,
                    EnvironmentRuntimeError::Conflict { .. } => StatusCode::CONFLICT,
                    EnvironmentRuntimeError::NotFound { .. } => StatusCode::NOT_FOUND,
                    EnvironmentRuntimeError::Internal { .. } => StatusCode::INTERNAL_SERVER_ERROR,
                };
                let code = match &error {
                    EnvironmentRuntimeError::InvalidRequest { code, .. }
                    | EnvironmentRuntimeError::Conflict { code, .. }
                    | EnvironmentRuntimeError::Internal { code, .. } => *code,
                    EnvironmentRuntimeError::NotFound { .. } => "environment_not_found",
                };
                (status, code, error.to_string())
            }
            Self::Wallet(error) => {
                let (status, code) = match &error {
                    WalletRuntimeError::InvalidRequest { code, .. } => {
                        (StatusCode::BAD_REQUEST, *code)
                    }
                    WalletRuntimeError::NotFound { .. } => {
                        (StatusCode::NOT_FOUND, "wallet_not_found")
                    }
                    WalletRuntimeError::Internal { code, .. } => {
                        (StatusCode::INTERNAL_SERVER_ERROR, *code)
                    }
                };
                (status, code, error.to_string())
            }
        };
        (
            status,
            Json(StudioApiErrorBody {
                error: StudioApiErrorDetails { code, message },
            }),
        )
            .into_response()
    }
}

#[cfg(not(debug_assertions))]
async fn embedded_ui(uri: Uri) -> Response {
    let requested_path = uri.path().trim_start_matches('/');
    let requested_path = if requested_path.is_empty() {
        "index.html"
    } else {
        requested_path
    };

    if let Some(file) = UI_DIR.get_file(requested_path) {
        return ui_file_response(requested_path, file.contents());
    }

    UI_DIR
        .get_file("index.html")
        .map(|index| ui_file_response("index.html", index.contents()))
        .unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}

#[cfg(any(not(debug_assertions), test))]
fn ui_file_response(path: &str, contents: &'static [u8]) -> Response {
    let content_type = match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("css") => "text/css; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        Some("ico") => "image/x-icon",
        Some("js") => "text/javascript; charset=utf-8",
        Some("json") | Some("map") => "application/json",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };

    (
        [
            ("content-type", content_type),
            ("content-encoding", "gzip"),
            ("vary", "Accept-Encoding"),
        ],
        contents,
    )
        .into_response()
}

#[cfg(test)]
mod embedded_ui_tests {
    use expect_test::expect;

    use super::ui_file_response;

    #[test]
    fn response_identifies_embedded_gzip_asset() {
        let response = ui_file_response("assets/app.js", b"compressed asset");
        let headers = response.headers();
        let actual = format!(
            "content-type: {}\ncontent-encoding: {}\nvary: {}",
            headers["content-type"].to_str().unwrap(),
            headers["content-encoding"].to_str().unwrap(),
            headers["vary"].to_str().unwrap(),
        );

        expect![[r"content-type: text/javascript; charset=utf-8
content-encoding: gzip
vary: Accept-Encoding"]]
        .assert_eq(&actual);
    }
}

#[cfg(test)]
mod proxy_header_tests {
    use std::fmt::Write as _;

    use axum::http::header::{CONTENT_TYPE, HOST, SET_COOKIE};
    use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
    use expect_test::expect;

    use super::{
        CapturedSubmissionBody, DeploymentSubmissionKind, MAX_DEPLOYMENT_SUBMISSION_BODY_BYTES,
        PublicToncenterApiKeys, TONCENTER_API_KEY_HEADER, apply_environment_upstream_auth,
        apply_upstream_headers, deployment_submission_accepted, deployment_submission_boc,
        rewrite_toncenter_docs_html, rewrite_toncenter_openapi_json,
        rewrite_toncenter_redirect_location, sensitive_header_value,
        should_forward_upstream_response_header, toncenter_upstream_path,
    };
    use crate::{
        EnvironmentConfig, EnvironmentEndpoints, EnvironmentStatus, PublicTonNetwork,
        StudioEnvironment,
    };

    #[test]
    fn public_toncenter_only_forwards_safe_request_headers_and_uses_server_api_key() {
        let mut incoming = HeaderMap::new();
        incoming.insert(HOST, HeaderValue::from_static("studio.local"));
        incoming.insert(
            TONCENTER_API_KEY_HEADER,
            HeaderValue::from_static("client-key"),
        );
        incoming.insert(
            "authorization",
            HeaderValue::from_static("Bearer browser-session"),
        );
        incoming.insert("cookie", HeaderValue::from_static("studio=session"));
        incoming.insert("forwarded", HeaderValue::from_static("for=192.0.2.10"));
        incoming.insert("x-forwarded-for", HeaderValue::from_static("192.0.2.10"));
        incoming.insert(
            "x-forwarded-host",
            HeaderValue::from_static("studio.example"),
        );
        incoming.insert("x-forwarded-proto", HeaderValue::from_static("https"));
        incoming.insert("origin", HeaderValue::from_static("https://studio.example"));
        incoming.insert(
            "referer",
            HeaderValue::from_static("https://studio.example/testnet"),
        );
        incoming.insert(
            "cf-access-jwt-assertion",
            HeaderValue::from_static("cloudflare-access-token"),
        );
        incoming.insert("x-test-marker", HeaderValue::from_static("forwarded"));
        incoming.insert("accept", HeaderValue::from_static("application/json"));
        incoming.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        incoming.insert("content-length", HeaderValue::from_static("12"));
        incoming.insert("content-encoding", HeaderValue::from_static("gzip"));
        incoming.insert("user-agent", HeaderValue::from_static("Acton Studio"));
        incoming.insert("if-none-match", HeaderValue::from_static("\"revision\""));
        let server_key = sensitive_header_value("server-key").expect("server key must be valid");
        let client = reqwest::Client::new();
        let testnet = remote_environment(PublicTonNetwork::Testnet, true);
        let mainnet = remote_environment(PublicTonNetwork::Mainnet, true);
        let managed = remote_environment(PublicTonNetwork::Testnet, false);

        let testnet_request = apply_upstream_headers(
            client.get("https://testnet.toncenter.com/api/v2"),
            &incoming,
            &testnet,
            Some(&server_key),
        )
        .build()
        .expect("testnet request must build");
        let mainnet_request = apply_upstream_headers(
            client.get("https://toncenter.com/api/v2"),
            &incoming,
            &mainnet,
            Some(&server_key),
        )
        .build()
        .expect("mainnet request must build");
        let managed_request = apply_upstream_headers(
            client.get("http://127.0.0.1:5411/api/v2"),
            &incoming,
            &managed,
            Some(&server_key),
        )
        .build()
        .expect("managed request must build");

        assert_eq!(testnet_request.headers(), mainnet_request.headers());
        let actual = request_headers_snapshot(&testnet_request, &managed_request);

        expect![[r#"PUBLIC TONCENTER
api key: server-key
api key sensitive: true
host: <missing>
authorization: <missing>
cookie: <missing>
forwarded: <missing>
x-forwarded-for: <missing>
x-forwarded-host: <missing>
x-forwarded-proto: <missing>
origin: <missing>
referer: <missing>
cf-access-jwt-assertion: <missing>
marker: <missing>
accept: application/json
accept-encoding: <missing>
content-type: application/json
content-length: 12
content-encoding: gzip
user-agent: Acton Studio
if-none-match: "revision"

MANAGED
api key: client-key
host: <missing>
authorization: Bearer browser-session
cookie: studio=session
forwarded: for=192.0.2.10
x-forwarded-for: 192.0.2.10
x-forwarded-host: studio.example
x-forwarded-proto: https
origin: https://studio.example
referer: https://studio.example/testnet
cf-access-jwt-assertion: cloudflare-access-token
marker: forwarded
accept: application/json
accept-encoding: <missing>
content-type: application/json
content-length: 12
content-encoding: gzip
user-agent: Acton Studio
if-none-match: "revision""#]]
        .assert_eq(&actual);
    }

    #[test]
    fn direct_public_toncenter_requests_use_their_network_api_key() {
        let mut api_keys = PublicToncenterApiKeys::default();
        api_keys.set(
            PublicTonNetwork::Testnet,
            sensitive_header_value("testnet-key"),
        );
        api_keys.set(
            PublicTonNetwork::Mainnet,
            sensitive_header_value("mainnet-key"),
        );
        let client = reqwest::Client::new();
        let testnet = remote_environment(PublicTonNetwork::Testnet, true);
        let mainnet = remote_environment(PublicTonNetwork::Mainnet, true);
        let managed = remote_environment(PublicTonNetwork::Testnet, false);
        let testnet_request = apply_environment_upstream_auth(
            client.get("https://testnet.toncenter.com/api/v3/accountStates"),
            &testnet,
            api_keys.for_environment(&testnet),
        )
        .build()
        .expect("testnet request must build");
        let mainnet_request = apply_environment_upstream_auth(
            client.get("https://toncenter.com/api/v3/accountStates"),
            &mainnet,
            api_keys.for_environment(&mainnet),
        )
        .build()
        .expect("mainnet request must build");
        let managed_request = apply_environment_upstream_auth(
            client.get("http://127.0.0.1:5411/api/v3/accountStates"),
            &managed,
            api_keys.get(PublicTonNetwork::Testnet),
        )
        .build()
        .expect("managed request must build");
        let actual = format!(
            "testnet api key: {}\ntestnet api key sensitive: {}\nmainnet api key: {}\nmainnet api key sensitive: {}\nmanaged api key: {}",
            header(&testnet_request, TONCENTER_API_KEY_HEADER),
            testnet_request
                .headers()
                .get(TONCENTER_API_KEY_HEADER)
                .is_some_and(HeaderValue::is_sensitive),
            header(&mainnet_request, TONCENTER_API_KEY_HEADER),
            mainnet_request
                .headers()
                .get(TONCENTER_API_KEY_HEADER)
                .is_some_and(HeaderValue::is_sensitive),
            header(&managed_request, TONCENTER_API_KEY_HEADER),
        );

        expect![[r"testnet api key: testnet-key
testnet api key sensitive: true
mainnet api key: mainnet-key
mainnet api key sensitive: true
managed api key: <missing>"]]
        .assert_eq(&actual);
    }

    #[test]
    fn public_toncenter_response_cannot_set_credentials() {
        let actual = format!(
            "PUBLIC TONCENTER\ncontent-type: {}\nset-cookie: {}\nx-api-key: {}\n\nMANAGED\ncontent-type: {}\nset-cookie: {}\nx-api-key: {}",
            should_forward_upstream_response_header(&CONTENT_TYPE, true),
            should_forward_upstream_response_header(&SET_COOKIE, true),
            should_forward_upstream_response_header(
                &HeaderName::from_static(TONCENTER_API_KEY_HEADER),
                true,
            ),
            should_forward_upstream_response_header(&CONTENT_TYPE, false),
            should_forward_upstream_response_header(&SET_COOKIE, false),
            should_forward_upstream_response_header(
                &HeaderName::from_static(TONCENTER_API_KEY_HEADER),
                false,
            ),
        );

        expect![[r"PUBLIC TONCENTER
content-type: true
set-cookie: false
x-api-key: false

MANAGED
content-type: true
set-cookie: true
x-api-key: true"]]
        .assert_eq(&actual);
    }

    #[test]
    fn toncenter_docs_schema_urls_stay_inside_the_environment_proxy() {
        let html = r#"<html><head></head><body><script>
const v2 = "/api/v2/openapi.json";
const v3 = '/api/v3/doc.json';
const upstream = "https://toncenter.com/api/v2/openapi.json";
</script></body></html>"#;
        let rewritten = rewrite_toncenter_docs_html(html.as_bytes(), "mainnet", "api/v3");
        let actual = String::from_utf8(rewritten).expect("rewritten documentation must be UTF-8");

        expect![[r#"<html><head><base href="/api/v1/environments/mainnet/rpc/api/v3/"></head><body><script>
const v2 = "/api/v1/environments/mainnet/rpc/api/v2/openapi.json";
const v3 = '/api/v1/environments/mainnet/rpc/api/v3/doc.json';
const upstream = "https://toncenter.com/api/v2/openapi.json";
</script></body></html>"#]]
        .assert_eq(&actual);
    }

    #[test]
    fn toncenter_docs_redirects_stay_inside_the_environment_proxy() {
        let location = HeaderValue::from_static("/api/v3/index.html");
        let rewritten = rewrite_toncenter_redirect_location(&location, "environment-10")
            .expect("TON Center redirect must be rewritten");

        expect!["/api/v1/environments/environment-10/rpc/api/v3/index.html"]
            .assert_eq(rewritten.to_str().expect("rewritten location must be text"));
    }

    #[test]
    fn toncenter_v3_root_is_resolved_before_reaching_the_browser() {
        let actual = [
            (axum::http::Method::GET, "api/v3"),
            (axum::http::Method::GET, "/api/v3/"),
            (axum::http::Method::POST, "api/v3"),
            (axum::http::Method::GET, "api/v3/transactions"),
        ]
        .map(|(method, path)| toncenter_upstream_path(&method, path))
        .join("\n");

        expect![[r"api/v3/index.html
api/v3/index.html
api/v3
api/v3/transactions"]]
        .assert_eq(&actual);
    }

    #[test]
    fn toncenter_openapi_requests_stay_inside_the_environment_proxy() {
        let document = br#"{"openapi":"3.1.1","paths":{"/api/v2/getMasterchainInfo":{}}}"#;
        let rewritten = rewrite_toncenter_openapi_json(document, "environment-10");
        let value: serde_json::Value =
            serde_json::from_slice(&rewritten).expect("rewritten schema must be JSON");
        let actual = serde_json::to_string_pretty(&value).expect("schema must serialize");

        expect![[r#"{
  "openapi": "3.1.1",
  "paths": {
    "/api/v2/getMasterchainInfo": {}
  },
  "servers": [
    {
      "url": "/api/v1/environments/environment-10/rpc"
    }
  ]
}"#]]
        .assert_eq(&actual);
    }

    #[test]
    fn toncenter_swagger_requests_stay_inside_the_environment_proxy() {
        let document = br#"{"swagger":"2.0","host":"","basePath":"","schemes":[],"paths":{"/api/v3/masterchainInfo":{}}}"#;
        let rewritten = rewrite_toncenter_openapi_json(document, "environment-10");
        let value: serde_json::Value =
            serde_json::from_slice(&rewritten).expect("rewritten schema must be JSON");
        let actual = serde_json::to_string_pretty(&value).expect("schema must serialize");

        expect![[r#"{
  "basePath": "/api/v1/environments/environment-10/rpc",
  "paths": {
    "/api/v3/masterchainInfo": {}
  },
  "swagger": "2.0"
}"#]]
        .assert_eq(&actual);
    }

    #[test]
    fn deployment_acceptance_requires_a_successful_json_envelope() {
        let actual = [
            (
                "success",
                StatusCode::OK,
                br#"{"ok":true,"result":{}}"#.as_slice(),
            ),
            ("ok false", StatusCode::OK, br#"{"ok":false}"#.as_slice()),
            (
                "json-rpc error",
                StatusCode::OK,
                br#"{"error":{"code":-32000}}"#.as_slice(),
            ),
            (
                "http error",
                StatusCode::BAD_REQUEST,
                br#"{"ok":true}"#.as_slice(),
            ),
            ("not json", StatusCode::OK, b"accepted".as_slice()),
        ]
        .map(|(label, status, body)| {
            format!("{label}: {}", deployment_submission_accepted(status, body))
        })
        .join("\n");

        expect![[r"success: true
ok false: false
json-rpc error: false
http error: false
not json: false"]]
        .assert_eq(&actual);
    }

    #[test]
    fn deployment_capture_discards_oversized_body_and_json_rpc_reads() {
        let mut capture = CapturedSubmissionBody {
            bytes: vec![0; MAX_DEPLOYMENT_SUBMISSION_BODY_BYTES - 1],
            overflowed: false,
        };
        capture.extend(&[1, 2]);
        assert!(capture.body().is_none());
        assert!(capture.bytes.is_empty());

        let read_body = br#"{
            "method":"runGetMethod",
            "params":{"boc":"not-a-deployment"}
        }"#;
        assert_eq!(
            deployment_submission_boc(DeploymentSubmissionKind::JsonRpc, None, read_body),
            None
        );
    }

    fn remote_environment(network: PublicTonNetwork, external: bool) -> StudioEnvironment {
        let descriptor = crate::environment_catalog::PUBLIC_TON_NETWORKS
            .iter()
            .find(|descriptor| descriptor.network == network)
            .expect("public TON network descriptor");
        let config = EnvironmentConfig::RemoteTonNetwork { network };
        if external {
            StudioEnvironment::new_external(
                descriptor.environment_id,
                descriptor.display_name,
                EnvironmentStatus::Running,
                config,
                EnvironmentEndpoints::default(),
            )
        } else {
            StudioEnvironment::new(
                "managed",
                "Managed",
                EnvironmentStatus::Running,
                config,
                EnvironmentEndpoints::default(),
            )
        }
    }

    fn request_headers_snapshot(public: &reqwest::Request, managed: &reqwest::Request) -> String {
        const HEADERS: &[(&str, &str)] = &[
            ("api key", TONCENTER_API_KEY_HEADER),
            ("host", "host"),
            ("authorization", "authorization"),
            ("cookie", "cookie"),
            ("forwarded", "forwarded"),
            ("x-forwarded-for", "x-forwarded-for"),
            ("x-forwarded-host", "x-forwarded-host"),
            ("x-forwarded-proto", "x-forwarded-proto"),
            ("origin", "origin"),
            ("referer", "referer"),
            ("cf-access-jwt-assertion", "cf-access-jwt-assertion"),
            ("marker", "x-test-marker"),
            ("accept", "accept"),
            ("accept-encoding", "accept-encoding"),
            ("content-type", "content-type"),
            ("content-length", "content-length"),
            ("content-encoding", "content-encoding"),
            ("user-agent", "user-agent"),
            ("if-none-match", "if-none-match"),
        ];
        let mut output = format!(
            "PUBLIC TONCENTER\napi key: {}\napi key sensitive: {}",
            header(public, TONCENTER_API_KEY_HEADER),
            public
                .headers()
                .get(TONCENTER_API_KEY_HEADER)
                .is_some_and(HeaderValue::is_sensitive),
        );
        for (label, name) in &HEADERS[1..] {
            let _ = write!(output, "\n{label}: {}", header(public, name));
        }
        output.push_str("\n\nMANAGED");
        for (label, name) in HEADERS {
            let _ = write!(output, "\n{label}: {}", header(managed, name));
        }
        output
    }

    fn header<'a>(request: &'a reqwest::Request, name: &str) -> &'a str {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("<missing>")
    }
}
