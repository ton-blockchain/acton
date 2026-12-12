use crate::{AdminOperation, AdminRequest};
use std::future::Future;
use std::pin::Pin;

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateEnvironmentRequest {
    pub name: String,
    pub config: CreateEnvironmentConfig,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FullTonAccountImport {
    pub source_environment_id: String,
    pub address: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip)]
    #[schema(ignore)]
    pub(crate) shard_account_boc_hex: Option<String>,
}

/// Imports source accounts through one recoverable hardfork. The caller must reuse
/// the ID after a lost response; Studio pins the resolved cells before submission.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportAccountsRequest {
    pub id: String,
    pub accounts: Vec<FullTonAccountImport>,
}

pub use acton_localnet::Node as FullTonNode;

/// User-selected properties for a node that Studio should join to a running network.
#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateFullTonNodeRequest {
    pub name: String,
    #[serde(default)]
    pub validator: bool,
    /// Temporarily stop the network and copy genesis chain data before joining.
    /// The new node generates its own keys and synchronizes any remaining blocks.
    #[serde(default)]
    pub copy_state: bool,
}

/// Controls whether Studio may remove a validator that still belongs to an elected set.
///
/// Normal removal is refused while the collector reports the node in the current or next set.
/// `force` exists for disposable development networks where preserving consensus is not required.
#[derive(Clone, Copy, Debug, Default, Deserialize, IntoParams, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query)]
pub struct RemoveFullTonNodeRequest {
    #[serde(default)]
    pub force: bool,
}

impl FullTonAccountImport {
    #[must_use]
    pub fn new(source_environment_id: impl Into<String>, address: impl Into<String>) -> Self {
        Self {
            source_environment_id: source_environment_id.into(),
            address: address.into(),
            name: None,
            shard_account_boc_hex: None,
        }
    }

    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CreateEnvironmentConfig {
    ActonSimulatedLocalnet {
        port: Option<u16>,
        fork_network: Option<String>,
        fork_block_number: Option<u64>,
        #[serde(default)]
        accounts: Vec<String>,
        rate_limit: Option<u32>,
        response_delay_ms: Option<u64>,
        block_time_ms: Option<u64>,
        #[serde(default)]
        no_mining: bool,
        #[serde(default)]
        mine_empty_blocks: bool,
    },
    FullTonNetwork {
        /// Genesis TOML supplied at creation; responses contain resolved defaults.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        genesis_toml: Option<String>,
        api_v2_port: Option<u16>,
        api_v3_port: Option<u16>,
        admin_port: Option<u16>,
        config_port: Option<u16>,
        observability_port: Option<u16>,
        /// Target interval between blocks written to zerostate config parameter 30.
        #[serde(skip_serializing_if = "Option::is_none")]
        block_time_ms: Option<u32>,
        /// Validator round duration used to derive zerostate election windows.
        #[serde(skip_serializing_if = "Option::is_none")]
        election_time_seconds: Option<u32>,
        #[serde(default)]
        imported_accounts: Vec<FullTonAccountImport>,
        #[serde(default)]
        accounts: Vec<String>,
        /// Resolved by the wallet runtime, never accepted from HTTP clients.
        #[serde(skip)]
        #[schema(ignore)]
        startup_wallets: Vec<acton_localnet::StartupWallet>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEnvironmentRequest {
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateEnvironmentSnapshotRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Snapshot inventory shared by both runtimes; compression details belong only to archives.
#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentSnapshot {
    pub id: String,
    pub name: Option<String>,
    pub created_at: u64,
    pub size_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_size_bytes: Option<u64>,
    pub masterchain_seqno: Option<u32>,
}

impl From<acton_localnet::Snapshot> for EnvironmentSnapshot {
    fn from(snapshot: acton_localnet::Snapshot) -> Self {
        Self {
            id: snapshot.id,
            name: snapshot.name,
            created_at: snapshot.created_at,
            size_bytes: snapshot.archive_size_bytes,
            state_size_bytes: Some(snapshot.state_size_bytes),
            masterchain_seqno: snapshot.masterchain_seqno,
        }
    }
}

impl From<ton_localnet::snapshots::Snapshot> for EnvironmentSnapshot {
    fn from(snapshot: ton_localnet::snapshots::Snapshot) -> Self {
        Self {
            id: snapshot.id,
            name: snapshot.name,
            created_at: snapshot.created_at,
            size_bytes: snapshot.size_bytes,
            state_size_bytes: None,
            masterchain_seqno: Some(snapshot.block_seqno),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentSnapshotOperationKind {
    Create,
    Restore,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentSnapshotOperationPhase {
    Preparing,
    Stopping,
    CreatingArchive,
    SavingState,
    RestoringState,
    ResettingIndexer,
    Starting,
    Completed,
    Failed,
}

pub use acton_localnet::StartupTimings as EnvironmentStartupTimings;

/// Browser-facing snapshot of a localnet startup operation
///
/// Studio exposes only progress fields that help explain startup. The local
/// filesystem log path and operation result remain owned by the localnet process
#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentStartupOperation {
    pub phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<acton_localnet::OperationProgress>,
    #[serde(default)]
    pub completed_steps: Vec<acton_localnet::OperationStep>,
}

/// Bounded live startup diagnostics displayed while a localnet opens
#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentStartupState {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation: Option<EnvironmentStartupOperation>,
    pub logs: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentSnapshotOperation {
    pub kind: EnvironmentSnapshotOperationKind,
    pub phase: EnvironmentSnapshotOperationPhase,
    pub started_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub startup_timings: Option<EnvironmentStartupTimings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl EnvironmentSnapshotOperation {
    #[must_use]
    pub const fn is_active(&self) -> bool {
        !matches!(
            self.phase,
            EnvironmentSnapshotOperationPhase::Completed
                | EnvironmentSnapshotOperationPhase::Failed
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EnvironmentConfig {
    ActonSimulatedLocalnet {
        port: u16,
        fork_network: Option<String>,
        fork_block_number: Option<u64>,
        accounts: Vec<String>,
        rate_limit: Option<u32>,
        response_delay_ms: Option<u64>,
        block_time_ms: Option<u64>,
        no_mining: bool,
        mine_empty_blocks: bool,
    },
    FullTonNetwork {
        /// Genesis TOML supplied at creation; responses contain resolved defaults.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        genesis_toml: Option<String>,
        /// Global network identifier fixed by the resolved genesis.
        global_id: i32,
        api_v2_port: u16,
        api_v3_port: u16,
        admin_port: u16,
        config_port: u16,
        observability_port: u16,
        /// Target interval between blocks fixed when Localton creates the network.
        #[serde(skip_serializing_if = "Option::is_none")]
        block_time_ms: Option<u32>,
        /// Validator round duration fixed when Localton creates the network.
        #[serde(skip_serializing_if = "Option::is_none")]
        election_time_seconds: Option<u32>,
        imported_accounts: Vec<FullTonAccountImport>,
        #[serde(default)]
        accounts: Vec<String>,
        nodes: Vec<FullTonNode>,
    },
    /// An existing local network. Studio owns its connection, never its processes.
    AttachedTonNetwork {
        global_id: i32,
    },
    RemoteTonNetwork {
        network: PublicTonNetwork,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum PublicTonNetwork {
    Testnet,
    Mainnet,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentCapability {
    ApiV2,
    ApiV3,
    ConfigApi,
    ControlApi,
    Explorer,
    Integration,
    TestnetFaucet,
    GramFaucet,
    JettonFaucet,
    Wallets,
    Simulator,
    Contracts,
    ApiCalls,
    Mining,
    TimeTravel,
    Snapshots,
    Observability,
    Health,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentEndpoints {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_v2: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_v3: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observability: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentNetwork {
    pub id: String,
    pub label: String,
    pub chain_id: i32,
    pub test_only: bool,
    pub supports_actions: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentStatus {
    Starting,
    Running,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentLifecycle {
    Managed,
    External,
}

#[derive(Clone, Debug, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StudioEnvironment {
    pub id: String,
    pub name: String,
    pub status: EnvironmentStatus,
    pub lifecycle: EnvironmentLifecycle,
    pub rpc_url: String,
    pub config: EnvironmentConfig,
    pub capabilities: Vec<EnvironmentCapability>,
    pub endpoints: EnvironmentEndpoints,
    pub network: EnvironmentNetwork,
    #[serde(skip)]
    #[schema(ignore)]
    pub runtime_endpoints: EnvironmentEndpoints,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub startup_timings: Option<EnvironmentStartupTimings>,
}

impl StudioEnvironment {
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        status: EnvironmentStatus,
        config: EnvironmentConfig,
        runtime_endpoints: EnvironmentEndpoints,
    ) -> Self {
        Self::with_lifecycle(
            id,
            name,
            status,
            EnvironmentLifecycle::Managed,
            config,
            runtime_endpoints,
        )
    }

    #[must_use]
    pub fn new_external(
        id: impl Into<String>,
        name: impl Into<String>,
        status: EnvironmentStatus,
        config: EnvironmentConfig,
        runtime_endpoints: EnvironmentEndpoints,
    ) -> Self {
        Self::with_lifecycle(
            id,
            name,
            status,
            EnvironmentLifecycle::External,
            config,
            runtime_endpoints,
        )
    }

    fn with_lifecycle(
        id: impl Into<String>,
        name: impl Into<String>,
        status: EnvironmentStatus,
        lifecycle: EnvironmentLifecycle,
        config: EnvironmentConfig,
        runtime_endpoints: EnvironmentEndpoints,
    ) -> Self {
        let capabilities = config.capabilities();
        let network = config.network();
        Self {
            id: id.into(),
            name: name.into(),
            status,
            lifecycle,
            rpc_url: String::new(),
            config,
            capabilities,
            endpoints: EnvironmentEndpoints::default(),
            network,
            runtime_endpoints,
            error: None,
            startup_timings: None,
        }
    }
}

impl EnvironmentConfig {
    #[must_use]
    pub fn capabilities(&self) -> Vec<EnvironmentCapability> {
        match self {
            Self::ActonSimulatedLocalnet { .. } => vec![
                EnvironmentCapability::ApiV2,
                EnvironmentCapability::ApiV3,
                EnvironmentCapability::ControlApi,
                EnvironmentCapability::Explorer,
                EnvironmentCapability::Integration,
                EnvironmentCapability::GramFaucet,
                EnvironmentCapability::JettonFaucet,
                EnvironmentCapability::Wallets,
                EnvironmentCapability::Simulator,
                EnvironmentCapability::Contracts,
                EnvironmentCapability::ApiCalls,
                EnvironmentCapability::Mining,
                EnvironmentCapability::TimeTravel,
                EnvironmentCapability::Snapshots,
            ],
            Self::FullTonNetwork { .. } => vec![
                EnvironmentCapability::ApiV2,
                EnvironmentCapability::ApiV3,
                EnvironmentCapability::ConfigApi,
                EnvironmentCapability::ControlApi,
                EnvironmentCapability::Explorer,
                EnvironmentCapability::Integration,
                EnvironmentCapability::GramFaucet,
                EnvironmentCapability::Wallets,
                EnvironmentCapability::Simulator,
                EnvironmentCapability::Contracts,
                EnvironmentCapability::ApiCalls,
                EnvironmentCapability::Snapshots,
                EnvironmentCapability::Observability,
                EnvironmentCapability::Health,
            ],
            Self::AttachedTonNetwork { .. } => vec![
                EnvironmentCapability::ApiV2,
                EnvironmentCapability::ApiV3,
                EnvironmentCapability::Explorer,
                EnvironmentCapability::Integration,
                EnvironmentCapability::Wallets,
                EnvironmentCapability::Simulator,
                EnvironmentCapability::Contracts,
                EnvironmentCapability::ApiCalls,
            ],
            Self::RemoteTonNetwork { network } => {
                let mut capabilities = vec![
                    EnvironmentCapability::ApiV2,
                    EnvironmentCapability::ApiV3,
                    EnvironmentCapability::Explorer,
                    EnvironmentCapability::Integration,
                    EnvironmentCapability::Wallets,
                    EnvironmentCapability::Simulator,
                    EnvironmentCapability::Contracts,
                    EnvironmentCapability::ApiCalls,
                ];
                if *network == PublicTonNetwork::Testnet {
                    capabilities.insert(4, EnvironmentCapability::TestnetFaucet);
                }
                capabilities
            }
        }
    }

    #[must_use]
    pub fn network(&self) -> EnvironmentNetwork {
        match self {
            Self::ActonSimulatedLocalnet {
                fork_network: Some(network),
                ..
            } => EnvironmentNetwork {
                id: network.clone(),
                label: match network.as_str() {
                    "mainnet" => "Mainnet fork".to_owned(),
                    "testnet" => "Testnet fork".to_owned(),
                    _ => format!("{network} fork"),
                },
                chain_id: -3,
                test_only: true,
                supports_actions: false,
            },
            Self::ActonSimulatedLocalnet { .. } => EnvironmentNetwork {
                id: "acton-simulator".to_owned(),
                label: "Simulator".to_owned(),
                chain_id: -3,
                test_only: true,
                supports_actions: false,
            },
            Self::FullTonNetwork { global_id, .. } => EnvironmentNetwork {
                id: "full-ton-network".to_owned(),
                label: "Localnet".to_owned(),
                chain_id: *global_id,
                test_only: true,
                supports_actions: true,
            },
            Self::AttachedTonNetwork { global_id } => EnvironmentNetwork {
                id: "attached-localnet".to_owned(),
                label: "Localnet".to_owned(),
                chain_id: *global_id,
                test_only: true,
                supports_actions: true,
            },
            Self::RemoteTonNetwork {
                network: PublicTonNetwork::Testnet,
            } => EnvironmentNetwork {
                id: "testnet".to_owned(),
                label: "Testnet".to_owned(),
                chain_id: -3,
                test_only: true,
                supports_actions: true,
            },
            Self::RemoteTonNetwork {
                network: PublicTonNetwork::Mainnet,
            } => EnvironmentNetwork {
                id: "mainnet".to_owned(),
                label: "Mainnet".to_owned(),
                chain_id: -239,
                test_only: false,
                supports_actions: true,
            },
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum EnvironmentRuntimeError {
    #[error("{message}")]
    InvalidRequest { code: &'static str, message: String },
    #[error("{message}")]
    Conflict { code: &'static str, message: String },
    #[error("Environment {environment_id} was not found")]
    NotFound { environment_id: String },
    #[error("{message}")]
    Internal { code: &'static str, message: String },
}

/// A simulator commits during the request; localnet confirmation runs independently.
/// Only pending changes need durable operation polling, never a repeated submission.
#[derive(Debug, Serialize, ToSchema)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NetworkConfigUpdate {
    Pending {
        operation: Box<acton_localnet::Operation>,
    },
    Applied {
        index: i32,
        masterchain_seqno: u32,
    },
}

pub type EnvironmentRuntimeFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, EnvironmentRuntimeError>> + Send + 'a>>;

pub trait EnvironmentRuntime: Send + Sync {
    /// Delegates background traffic to a managed localnet. The localnet process
    /// owns scheduling, credentials, cancellation and persistent run counters.
    fn network_activity(
        &self,
        _environment_id: &str,
        _command: Option<acton_localnet::activity::ActivityCommand>,
    ) -> EnvironmentRuntimeFuture<'_, acton_localnet::activity::ActivityState> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_activity_unavailable",
                message: "Activity generation is available for localnet environments".to_owned(),
            })
        })
    }

    fn list(&self) -> EnvironmentRuntimeFuture<'_, Vec<StudioEnvironment>>;

    fn get(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment>;

    fn create(
        &self,
        request: CreateEnvironmentRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment>;

    fn update(
        &self,
        environment_id: &str,
        request: UpdateEnvironmentRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment>;

    fn delete(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, ()>;

    fn stop(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment>;

    fn restart(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment>;

    /// Returns live infrastructure health when the environment has an external owner.
    /// Implementations must not infer service state from saved environment metadata.
    fn health(
        &self,
        _environment_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, acton_localnet::NetworkHealth> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_health_unavailable",
                message: "Health diagnostics are not available for this environment".to_owned(),
            })
        })
    }

    /// Reads bounded startup state without starting or mutating the environment
    fn startup_state(
        &self,
        _environment_id: &str,
        _tail: usize,
    ) -> EnvironmentRuntimeFuture<'_, EnvironmentStartupState> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_startup_state_unavailable",
                message: "Startup diagnostics are available for localnet environments".to_owned(),
            })
        })
    }

    /// Delegates a parameter mutation to its network owner and reports completion or progress.
    /// Studio never signs localnet changes or edits the simulator's database directly.
    fn update_network_config(
        &self,
        _environment_id: &str,
        _request: acton_localnet::UpdateNetworkConfig,
    ) -> EnvironmentRuntimeFuture<'_, NetworkConfigUpdate> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_config_unavailable",
                message: "Configuration editing is unavailable for this environment".to_owned(),
            })
        })
    }

    /// Reads durable mutation progress without resubmitting an accepted request.
    fn localnet_operation(
        &self,
        _environment_id: &str,
        _operation_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, acton_localnet::Operation> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_config_unavailable",
                message: "Localnet operations are unavailable for this environment".to_owned(),
            })
        })
    }

    fn add_full_ton_node(
        &self,
        _environment_id: &str,
        _request: CreateFullTonNodeRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_nodes_unavailable",
                message: "Nodes can only be added to a managed full TON network".to_owned(),
            })
        })
    }

    /// Stops a managed validator from entering future elections while it remains a full node.
    ///
    /// The current elected set is immutable, so callers must continue observing the node until it
    /// is absent from both the current and next sets before removal becomes safe.
    fn leave_full_ton_validation(
        &self,
        _environment_id: &str,
        _node_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_nodes_unavailable",
                message:
                    "Validator participation can only be changed in a managed full TON network"
                        .to_owned(),
            })
        })
    }

    /// Enables future election participation for a managed full node.
    ///
    /// Localton promotes a regular full node to validator mode when needed. The node does not join
    /// the active validator set immediately: it must submit an election request and wait until the
    /// elected set containing it becomes active.
    fn enter_full_ton_validation(
        &self,
        _environment_id: &str,
        _node_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_nodes_unavailable",
                message:
                    "Validator participation can only be changed in a managed full TON network"
                        .to_owned(),
            })
        })
    }

    /// Starts or stops one joined node without removing its identity or persistent state.
    /// The network owner stays online; explicit stop intent survives environment restarts.
    fn set_full_ton_node_running(
        &self,
        _environment_id: &str,
        _node_id: &str,
        _running: bool,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_nodes_unavailable",
                message: "Nodes can only be started or stopped in a managed full TON network"
                    .to_owned(),
            })
        })
    }

    fn remove_full_ton_node(
        &self,
        _environment_id: &str,
        _node_id: &str,
        _request: RemoveFullTonNodeRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "environment_nodes_unavailable",
                message: "Nodes can only be removed from a managed full TON network".to_owned(),
            })
        })
    }

    /// Checks whether this exact import has already been prepared, so retries do
    /// not fetch a newer source state. A reused ID with different input is rejected.
    fn has_account_import(
        &self,
        _environment_id: &str,
        _request: ImportAccountsRequest,
    ) -> EnvironmentRuntimeFuture<'_, bool> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "account_import_unavailable",
                message: "Account imports require a managed full TON network".into(),
            })
        })
    }

    /// Saves resolved source cells before admitting the hardfork. Successful imports
    /// are registered in Contracts independently of the requesting browser.
    fn import_accounts(
        &self,
        _environment_id: &str,
        _request: ImportAccountsRequest,
    ) -> EnvironmentRuntimeFuture<'_, AdminOperation> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "account_import_unavailable",
                message: "Account imports require a managed full TON network".into(),
            })
        })
    }

    /// Admits an edit in the owning localnet service. The request ID makes retries
    /// safe after a lost response; the service continues work after callers disconnect.
    fn start_admin(
        &self,
        _environment_id: &str,
        _request: AdminRequest,
    ) -> EnvironmentRuntimeFuture<'_, AdminOperation> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Conflict {
                code: "admin_unavailable",
                message: "Administrative edits require a managed full TON network".into(),
            })
        })
    }

    /// Reads a durable result by ID, or the latest result, without waiting for an
    /// in-progress network edit. Finished imports are registered before returning.
    fn admin_operation(
        &self,
        _environment_id: &str,
        _operation_id: Option<&str>,
    ) -> EnvironmentRuntimeFuture<'_, Option<AdminOperation>> {
        Box::pin(async { Ok(None) })
    }

    fn list_snapshots(
        &self,
        _environment_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, Vec<EnvironmentSnapshot>> {
        snapshots_unavailable()
    }

    fn create_snapshot(
        &self,
        _environment_id: &str,
        _request: CreateEnvironmentSnapshotRequest,
    ) -> EnvironmentRuntimeFuture<'_, EnvironmentSnapshotOperation> {
        snapshots_unavailable()
    }

    fn restore_snapshot(
        &self,
        _environment_id: &str,
        _snapshot_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, EnvironmentSnapshotOperation> {
        snapshots_unavailable()
    }

    fn delete_snapshot(
        &self,
        _environment_id: &str,
        _snapshot_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, ()> {
        snapshots_unavailable()
    }

    /// Imports a saved file into the inventory without replacing the current environment state.
    fn import_snapshot(
        &self,
        _environment_id: &str,
        _name: Option<String>,
        _json: Vec<u8>,
    ) -> EnvironmentRuntimeFuture<'_, EnvironmentSnapshot> {
        snapshots_unavailable()
    }

    /// Exports the selected saved snapshot rather than capturing the current live state.
    fn export_snapshot(
        &self,
        _environment_id: &str,
        _snapshot_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, Vec<u8>> {
        snapshots_unavailable()
    }

    fn snapshot_operation(
        &self,
        _environment_id: &str,
    ) -> EnvironmentRuntimeFuture<'_, Option<EnvironmentSnapshotOperation>> {
        snapshots_unavailable()
    }

    fn shutdown(&self) -> EnvironmentRuntimeFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn snapshots_unavailable<T>() -> EnvironmentRuntimeFuture<'static, T> {
    Box::pin(async {
        Err(EnvironmentRuntimeError::Conflict {
            code: "environment_snapshots_unavailable",
            message: "Snapshots are not available for this environment".to_owned(),
        })
    })
}

pub(crate) struct EmptyEnvironmentRuntime;

impl EnvironmentRuntime for EmptyEnvironmentRuntime {
    fn list(&self) -> EnvironmentRuntimeFuture<'_, Vec<StudioEnvironment>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn create(
        &self,
        _request: CreateEnvironmentRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        Box::pin(async {
            Err(EnvironmentRuntimeError::Internal {
                code: "environment_runtime_unavailable",
                message: "Environment runtime is not configured".to_owned(),
            })
        })
    }

    fn get(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move { Err(EnvironmentRuntimeError::NotFound { environment_id }) })
    }

    fn update(
        &self,
        environment_id: &str,
        _request: UpdateEnvironmentRequest,
    ) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move { Err(EnvironmentRuntimeError::NotFound { environment_id }) })
    }

    fn delete(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, ()> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move { Err(EnvironmentRuntimeError::NotFound { environment_id }) })
    }

    fn stop(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move { Err(EnvironmentRuntimeError::NotFound { environment_id }) })
    }

    fn restart(&self, environment_id: &str) -> EnvironmentRuntimeFuture<'_, StudioEnvironment> {
        let environment_id = environment_id.to_owned();
        Box::pin(async move { Err(EnvironmentRuntimeError::NotFound { environment_id }) })
    }
}
