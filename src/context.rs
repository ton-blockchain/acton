use crate::file_build_cache::FileBuildCache;
use crate::retrace::TolkTraceInfo;
use crate::tonconnect::TonConnectContext;
use acton_config::config;
use acton_config::config::{ActonConfig, ContractConfig, Explorer, WalletsConfig};
use acton_config::test::BacktraceMode;
use acton_debug::replayer::StepMode;
use acton_debug::{ChildDebugContextSpec, ReplayerDebugSession};
use log::warn;
use num_bigint::BigInt;
use rston::boc::Boc;
use rston::cell::{Cell, CellBuilder, CellFamily, HashBytes, Store};
use rston::dict::Dict;
use rston::models::vm::{ContData, Tuple, TupleItem};
use rston::models::{IntAddr, LibDescr, StdAddr, Transaction};
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;
use std::collections::VecDeque;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, LazyLock};
use tolk_compiler::SourceMap;
use tolk_compiler::abi::ContractABI;
use tolk_compiler::types_kernel::TyIdx;
use tolk_source_map::SourceLocation;
use ton_api::{Network, TonApiClient};
use ton_emulator::emulator::{Emulator, SendMessageResult, SendMessageResultSuccess};
use ton_emulator::world_state::WorldState;
use ton_executor::ExecutorVerbosity;
use ton_executor::get::GetMethodResultSuccess;

#[derive(Debug)]
pub struct DebugStopRequested;

// Keep in sync with `impl.treasuryCode()` in `lib/emulation/testing.tolk`.
pub(crate) const TREASURY_CODE_BOC64: &str = "te6cckEBBAEARQABFP8A9KQT9LzyyAsBAgEgAwIAWvLT/+1E0NP/0RK68qL0BNH4AH+OFiGAEPR4b6UgmALTB9QwAfsAkTLiAbPmWwAE0jD+omUe";

static TREASURY_CODE_HASH: LazyLock<HashBytes> = LazyLock::new(|| {
    let code =
        Boc::decode_base64(TREASURY_CODE_BOC64).expect("testing.treasury code BoC must be valid");
    code_lookup_hash(&code)
});

#[must_use]
pub(crate) fn is_treasury_code_hash(code_hash: &HashBytes) -> bool {
    code_hash == &*TREASURY_CODE_HASH
}

#[must_use]
pub(crate) fn is_treasury_code(code: &Cell) -> bool {
    is_treasury_code_hash(&code_lookup_hash(code))
}

impl std::fmt::Display for DebugStopRequested {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Debug session stopped")
    }
}

impl std::error::Error for DebugStopRequested {}

#[must_use]
pub fn is_debug_stop_requested(err: &anyhow::Error) -> bool {
    err.downcast_ref::<DebugStopRequested>().is_some()
}

#[derive(Debug, Clone)]
pub struct AssertBinFailure {
    pub operator: String,
    pub left: Tuple,
    pub left_ty_idx: TyIdx,
    pub right: Tuple,
    pub right_ty_idx: TyIdx,
    pub source_map: Arc<SourceMap>,
    pub message: Option<String>,
    pub location: Option<SourceLocation>,
}

impl AssertBinFailure {
    #[must_use]
    pub fn is_ord(&self) -> bool {
        self.operator == "<"
            || self.operator == ">"
            || self.operator == "<="
            || self.operator == ">="
    }
}

#[derive(Debug, Clone)]
pub struct FailAssertFailure {
    pub message: Option<String>,
    pub location: Option<SourceLocation>,
}

#[derive(Debug, Clone)]
pub struct AssertDecimalFailure {
    pub left: String,
    pub right: String,
    pub message: Option<String>,
    pub location: Option<SourceLocation>,
}

/// Diagnostic context retained for one getter execution, including deferred assertions.
/// VM logs and ABI belong to that invocation; an assertion can add its own explanation.
#[derive(Debug, Clone)]
pub struct GetMethodAssertFailure {
    /// An assertion-specific explanation, or None for a failed getter unwrap.
    pub message: Option<String>,
    pub get_method_presentation: String,
    pub vm_exit_code: i32,
    pub suggested_name: Option<String>,
    pub vm_log: Arc<str>,
    pub missing_libraries: Vec<String>,
    pub source_map: Arc<SourceMap>,
    pub abi: Option<Arc<ContractABI>>,
    pub caller_trace: Option<TolkTraceInfo>,
    pub location: Option<SourceLocation>,
}

/// A display-only search param: either a concrete value or a `<function>` marker.
#[derive(Debug, Clone)]
pub enum DisplayParam<T> {
    Value(T),
    Function,
}

#[derive(Debug, Clone)]
pub struct TransactionNotFoundParams {
    pub to: Option<DisplayParam<IntAddr>>,
    pub from: Option<DisplayParam<IntAddr>>,
    pub value: Option<DisplayParam<BigInt>>,
    pub exit_code: Option<DisplayParam<u32>>,
    pub success: Option<DisplayParam<bool>>,
    pub aborted: Option<DisplayParam<bool>>,
    pub deploy: Option<DisplayParam<bool>>,
    pub bounce: Option<DisplayParam<bool>>,
    pub bounced: Option<DisplayParam<bool>>,
    pub opcode: Option<DisplayParam<u32>>,
    pub action_exit_code: Option<DisplayParam<i32>>,
    pub send_mode: Option<DisplayParam<u32>>,
    pub compute_phase_skipped: Option<DisplayParam<bool>>,
    pub body: Option<DisplayParam<Cell>>,
    pub state_init: Option<DisplayParam<Cell>>,
}

/// A search field parsed from `SearchParams`.
/// Tag 0 = absent, tag 1 = user-provided predicate, tag 2 = plain value converted to predicate.
#[derive(Debug, Clone)]
pub struct SearchField {
    /// 1 = user predicate (display as `<predicate>`), 2 = value-based (display as `<value>`)
    pub tag: u8,
    pub predicate: ContData,
}

/// Parsed search params from `SearchParams` union fields.
/// Each field is either a predicate (with tag for display) or absent (None).
#[derive(Debug, Clone, Default)]
pub struct ParsedSearchParams {
    pub to: Option<SearchField>,
    pub from: Option<SearchField>,
    pub value: Option<SearchField>,
    pub exit_code: Option<SearchField>,
    pub success: Option<SearchField>,
    pub aborted: Option<SearchField>,
    pub deploy: Option<SearchField>,
    pub bounce: Option<SearchField>,
    pub bounced: Option<SearchField>,
    pub opcode: Option<SearchField>,
    pub action_exit_code: Option<SearchField>,
    pub send_mode: Option<SearchField>,
    pub compute_phase_skipped: Option<SearchField>,
    pub body: Option<SearchField>,
    pub state_init: Option<SearchField>,
}

#[derive(Debug, Clone)]
pub struct TransactionGenericAssertFailure {
    pub message: Option<String>,
    pub location: Option<SourceLocation>,
    pub txs: Vec<TupleItem>,
    pub parsed_txs: Vec<Transaction>,
    pub params: TransactionNotFoundParams,
}

#[derive(Debug, Clone)]
pub struct ExternalMessageNotFoundFailure {
    pub message: Option<String>,
    pub location: Option<SourceLocation>,
    pub txs: Vec<TupleItem>,
    pub message_name: String,
    pub opcode: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ExternalSendNotAcceptedFailure {
    pub message: String,
    pub reason: String,
    pub external_not_accepted: bool,
    pub vm_exit_code: Option<i32>,
    pub diagnostic_id: Option<u64>,
    pub missing_libraries: Vec<String>,
    pub destination: Option<StdAddr>,
    pub location: Option<SourceLocation>,
}

#[derive(Debug, Clone)]
pub struct WalletNotFoundFailure {
    pub wallet_name: String,
    pub location: Option<SourceLocation>,
}

#[derive(Debug, Clone)]
pub enum AssertFailure {
    Bin(AssertBinFailure),
    Decimal(AssertDecimalFailure),
    Fail(FailAssertFailure),
    Assume(FailAssertFailure),
    GetMethod(GetMethodAssertFailure),
    TransactionNotFound(TransactionGenericAssertFailure),
    TransactionIsFound(TransactionGenericAssertFailure),
    ExternalMessageNotFound(ExternalMessageNotFoundFailure),
    ExternalSendNotAccepted(ExternalSendNotAcceptedFailure),
    WalletNotFound(WalletNotFoundFailure),
}

impl AssertFailure {
    #[must_use]
    pub fn message(&self) -> Option<String> {
        match self {
            AssertFailure::Bin(arg) => arg.message.clone(),
            AssertFailure::Decimal(arg) => arg.message.clone(),
            AssertFailure::Fail(arg) | AssertFailure::Assume(arg) => arg.message.clone(),
            AssertFailure::GetMethod(_) | AssertFailure::WalletNotFound(_) => None, // Formatted in FormatterContext
            AssertFailure::ExternalSendNotAccepted(arg) => {
                if arg.external_not_accepted {
                    Some("External message was not accepted".to_owned())
                } else {
                    Some("External send failed before producing transactions".to_owned())
                }
            }
            AssertFailure::TransactionNotFound(arg) | AssertFailure::TransactionIsFound(arg) => {
                arg.message.clone()
            }
            AssertFailure::ExternalMessageNotFound(arg) => arg.message.clone(),
        }
    }

    #[must_use]
    pub fn location(&self) -> Option<SourceLocation> {
        match self {
            AssertFailure::Bin(arg) => arg.location.clone(),
            AssertFailure::Decimal(arg) => arg.location.clone(),
            AssertFailure::Fail(arg) | AssertFailure::Assume(arg) => arg.location.clone(),
            AssertFailure::GetMethod(arg) => arg.location.clone(),
            AssertFailure::TransactionNotFound(arg) | AssertFailure::TransactionIsFound(arg) => {
                arg.location.clone()
            }
            AssertFailure::ExternalMessageNotFound(arg) => arg.location.clone(),
            AssertFailure::ExternalSendNotAccepted(arg) => arg.location.clone(),
            AssertFailure::WalletNotFound(arg) => arg.location.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BuildCache {
    pub built: FxHashMap<PathBuf, CompilationResult>,
    /// Named contracts whose generated dependencies are current for this run.
    /// Explicit-path builds do not prepare manifest dependencies.
    pub(crate) prepared_contracts: FxHashSet<String>,
}

impl Default for BuildCache {
    fn default() -> Self {
        Self::new()
    }
}

impl BuildCache {
    #[must_use]
    pub fn new() -> Self {
        Self {
            built: FxHashMap::default(),
            prepared_contracts: FxHashSet::default(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn memoize(
        &mut self,
        name: &str,
        display_name: &str,
        path: &Path,
        code: &str,
        code_hash: HashBytes,
        source_map: Arc<SourceMap>,
        abi: Option<Arc<ContractABI>>,
    ) {
        self.built.insert(
            path.to_owned(),
            CompilationResult {
                name: name.to_owned(),
                display_name: display_name.to_owned(),
                code_boc64: code.to_owned(),
                code_hash,
                source_map,
                abi,
            },
        );
    }

    #[must_use]
    pub fn result_for_code(&self, code: &Option<Cell>) -> Option<(PathBuf, CompilationResult)> {
        let Some(code) = code else { return None };
        let code_hash = code_lookup_hash(code);
        self.built
            .iter()
            .find(|(_, result)| result.code_hash == code_hash)
            .map(|(name, result)| ((*name).clone(), (*result).clone()))
    }

    #[must_use]
    pub(crate) fn prioritized_results(
        &self,
        preferred: impl IntoIterator<Item = CompilationResult>,
    ) -> Vec<CompilationResult> {
        let mut results = Vec::new();
        let mut seen = FxHashSet::default();
        for preferred in preferred {
            if seen.insert(Self::result_key(&preferred)) {
                results.push(preferred);
            }
        }

        let mut fallback_results = self.built.iter().collect::<Vec<_>>();
        fallback_results.sort_by(|(left_path, left), (right_path, right)| {
            left.name
                .cmp(&right.name)
                .then_with(|| left_path.cmp(right_path))
        });
        for (_, result) in fallback_results {
            if seen.insert(Self::result_key(result)) {
                results.push(result.clone());
            }
        }

        results
    }

    #[must_use]
    pub(crate) fn message_name_by_opcode(
        &self,
        opcode: u32,
        preferred: impl IntoIterator<Item = CompilationResult>,
    ) -> Option<String> {
        self.prioritized_results(preferred)
            .into_iter()
            .find_map(|result| result.message_name_by_opcode(opcode))
    }

    fn result_key(result: &CompilationResult) -> String {
        format!("{}:{}", result.name, result.code_hash)
    }
}

pub(crate) fn code_lookup_hash(code: &Cell) -> HashBytes {
    if code.is_exotic() {
        let mut code_slice = code.as_slice_allow_exotic();
        // Fift's `hash>libref` stores tag 2 followed by the real code hash. Accounts
        // deployed through that library reference still need to resolve to the source
        // map and ABI of the compiled ordinary code.
        if code_slice.load_uint(8) == Ok(2)
            && let Ok(hash) = code_slice.load_u256()
        {
            return hash;
        }
    }

    *code.repr_hash()
}

#[derive(Debug, Clone)]
pub struct CompilationResult {
    pub name: String,
    pub display_name: String,
    pub code_boc64: String,
    pub code_hash: HashBytes,
    pub source_map: Arc<SourceMap>,
    pub abi: Option<Arc<ContractABI>>,
}

impl CompilationResult {
    #[must_use]
    pub(crate) fn message_name_by_opcode(&self, opcode: u32) -> Option<String> {
        ContractABI::find_message_name_by_opcode_with_symbols(
            self.source_map.as_ref(),
            self.abi.as_deref(),
            opcode,
        )
        .map(str::to_owned)
    }
}

pub(crate) fn compile_project_contract_with_cache(
    acton_config: &ActonConfig,
    project_root: &Path,
    contract_id: &str,
    contract: &ContractConfig,
    need_debug_info: bool,
    file_cache: Option<&mut FileBuildCache>,
) -> anyhow::Result<(PathBuf, CompilationResult)> {
    let path = contract.absolute_source_path(project_root);
    let path_display = path.display().to_string();

    let result = if let Some(file_cache) = file_cache {
        if let Some(cached) = file_cache.get(&path_display, need_debug_info, false, false) {
            tolk_compiler::compiler::CompilerResultSuccess {
                fift_code: cached.fift_code.unwrap_or_default(),
                code_boc64: cached.code_boc64,
                code_hash_hex: cached.code_hash_hex,
                source_map: cached.source_map,
                debug_marks_base64: cached.debug_marks_base64,
                symbol_types_json: cached.symbol_types_json,
                debug_marks_json: cached.debug_marks_json,
                abi: cached.abi,
            }
        } else {
            let result = compile_project_contract(acton_config, &path, need_debug_info)?;
            if let Err(err) = file_cache.put(&path_display, &result, need_debug_info, false, false)
            {
                warn!("Failed to cache build for {path_display}: {err}");
            }
            result
        }
    } else {
        compile_project_contract(acton_config, &path, need_debug_info)?
    };

    Ok((
        path,
        CompilationResult {
            name: contract_id.to_owned(),
            display_name: contract.display_name(contract_id).to_owned(),
            code_boc64: result.code_boc64,
            code_hash: HashBytes::from_str(&result.code_hash_hex)?,
            source_map: Arc::new(result.source_map.unwrap_or_default()),
            abi: result.abi.map(Into::into),
        },
    ))
}

fn compile_project_contract(
    acton_config: &ActonConfig,
    path: &Path,
    need_debug_info: bool,
) -> anyhow::Result<tolk_compiler::compiler::CompilerResultSuccess> {
    let mappings = acton_config.mappings();
    match tolk_compiler::Compiler::new()
        .with_mappings(&mappings)
        .compile(path, need_debug_info)
    {
        tolk_compiler::CompilerResult::Success(result) => Ok(result),
        tolk_compiler::CompilerResult::Error(error) => anyhow::bail!("{}", error.message.trim()),
    }
}

#[derive(Debug, Clone)]
pub struct KnownAddress {
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct KnownAddresses {
    pub addresses: FxHashMap<StdAddr, KnownAddress>,
}

impl Default for KnownAddresses {
    fn default() -> Self {
        Self::new()
    }
}

impl KnownAddresses {
    #[must_use]
    pub fn new() -> Self {
        Self {
            addresses: FxHashMap::default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Emulations {
    pub name: String,
    pub messages: Vec<Vec<SendMessageResultSuccess>>,
    pub failed_messages: Vec<Vec<FailedSendMessageResult>>,
    pub trace_position_by_tx_lt: FxHashMap<u64, TracePosition>,
    pub trace_names: FxHashMap<u64, String>,
    pub traces_hidden_from_ui: FxHashSet<u64>,
    pub get_methods: Vec<GetMethodResultSuccess>,
}

#[derive(Clone, Copy, Debug)]
pub struct TracePosition {
    pub trace_index: usize,
    pub tx_index: usize,
}

#[derive(Clone, Debug)]
pub struct FailedSendMessageResult {
    pub diagnostic_id: u64,
    pub error: String,
    pub external_not_accepted: bool,
    /// The code that produced the log, even if a later send changes the account.
    pub code: Option<Cell>,
    pub vm_log: Option<String>,
    pub vm_exit_code: Option<i64>,
    pub executor_logs: Option<Arc<str>>,
    pub missing_libraries: FxHashSet<String>,
}

impl Emulations {
    #[must_use]
    pub fn trace_name(&self, trace_transactions: &[SendMessageResultSuccess]) -> Option<&str> {
        let root_lt = trace_transactions.first()?.transaction.lt;
        self.trace_names.get(&root_lt).map(String::as_str)
    }

    #[must_use]
    pub fn is_trace_hidden_from_ui(&self, trace_transactions: &[SendMessageResultSuccess]) -> bool {
        let Some(root_lt) = trace_transactions.first().map(|tx| tx.transaction.lt) else {
            return false;
        };

        self.traces_hidden_from_ui.contains(&root_lt)
    }
}

#[derive(Clone, Debug)]
pub struct EmulationsState {
    pub results: FxHashMap<String, Emulations>,
    next_failed_message_id: u64,
    get_method_diagnostics: Vec<GetMethodAssertFailure>,
}

impl Default for EmulationsState {
    fn default() -> Self {
        Self::new()
    }
}

impl EmulationsState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            results: FxHashMap::default(),
            next_failed_message_id: 1,
            get_method_diagnostics: Vec::new(),
        }
    }

    #[must_use]
    pub fn results_of(&self, id: &str) -> Option<&Emulations> {
        self.results.get(id)
    }

    pub fn messages(&self) -> impl Iterator<Item = &SendMessageResultSuccess> {
        self.results
            .values()
            .flat_map(|res| &res.messages)
            .flatten()
    }

    /// Includes failed sends from every trace, including traces without transactions.
    pub(crate) fn failed_messages(&self) -> impl Iterator<Item = &FailedSendMessageResult> {
        self.results
            .values()
            .flat_map(|result| result.failed_messages.iter().flatten())
    }

    pub fn get_methods(&self) -> impl Iterator<Item = &GetMethodResultSuccess> {
        self.results.values().flat_map(|res| &res.get_methods)
    }

    pub fn save_message(&mut self, env_name: &str, message: Vec<SendMessageResult>) -> usize {
        let (successful_messages, failed_messages) =
            split_send_message_results(&message, &mut self.next_failed_message_id);
        let emulations = self.emulations_mut(env_name);
        emulations.messages.push(successful_messages);
        emulations.failed_messages.push(failed_messages);
        let trace_index = emulations.messages.len() - 1;
        let tx_lts = emulations.messages[trace_index]
            .iter()
            .map(|result| result.transaction.lt)
            .collect::<Vec<_>>();
        index_trace_transactions(emulations, trace_index, &tx_lts);
        trace_index
    }

    pub fn append_message_to_trace(
        &mut self,
        env_name: &str,
        trace_index: usize,
        message: Vec<SendMessageResult>,
    ) -> usize {
        let (successful_messages, failed_messages) =
            split_send_message_results(&message, &mut self.next_failed_message_id);
        let emulations = self.emulations_mut(env_name);

        if trace_index >= emulations.messages.len()
            || trace_index >= emulations.failed_messages.len()
        {
            emulations.messages.push(successful_messages);
            emulations.failed_messages.push(failed_messages);
            let trace_index = emulations.messages.len() - 1;
            let tx_lts = emulations.messages[trace_index]
                .iter()
                .map(|result| result.transaction.lt)
                .collect::<Vec<_>>();
            index_trace_transactions(emulations, trace_index, &tx_lts);
            return trace_index;
        }

        emulations.messages[trace_index].extend(successful_messages);
        emulations.failed_messages[trace_index].extend(failed_messages);
        recompute_trace_child_transactions(&mut emulations.messages[trace_index]);
        let tx_lts = emulations.messages[trace_index]
            .iter()
            .map(|result| result.transaction.lt)
            .collect::<Vec<_>>();
        index_trace_transactions(emulations, trace_index, &tx_lts);
        trace_index
    }

    pub fn save_get_method(&mut self, env_name: &str, get_method: GetMethodResultSuccess) {
        self.results
            .entry(env_name.to_owned())
            .or_insert_with(|| Emulations {
                name: env_name.to_owned(),
                messages: vec![],
                failed_messages: vec![],
                trace_position_by_tx_lt: FxHashMap::default(),
                trace_names: FxHashMap::default(),
                traces_hidden_from_ui: FxHashSet::default(),
                get_methods: vec![],
            })
            .get_methods
            .push(get_method);
    }

    /// Retains invocation diagnostics until the emulation state is dropped.
    /// Handles remain stable across subsequent getters and state clones used by test setup.
    pub fn save_get_method_diagnostic(&mut self, diagnostic: GetMethodAssertFailure) -> usize {
        let diagnostic_id = self.get_method_diagnostics.len();
        self.get_method_diagnostics.push(diagnostic);
        diagnostic_id
    }

    /// Retrieves the original getter context for a deferred unwrap or exit-code assertion.
    #[must_use]
    pub fn get_method_diagnostic(&self, diagnostic_id: usize) -> Option<&GetMethodAssertFailure> {
        self.get_method_diagnostics.get(diagnostic_id)
    }

    pub fn save_trace_name(&mut self, env_name: &str, lt: u64, trace_name: String) {
        let Some(emulations) = self.results.get_mut(env_name) else {
            return;
        };

        let trace_root_lt = trace_root_lt_for(emulations, lt);
        emulations.trace_names.insert(trace_root_lt, trace_name);
    }

    pub fn hide_trace_from_ui(&mut self, env_name: &str, lt: u64) {
        let Some(emulations) = self.results.get_mut(env_name) else {
            return;
        };

        let trace_root_lt = trace_root_lt_for(emulations, lt);
        emulations.traces_hidden_from_ui.insert(trace_root_lt);
    }

    #[must_use]
    pub fn find_trace_segment_by_tx_lt_range(
        &self,
        env_name: &str,
        first_tx_lt: u64,
        last_tx_lt: u64,
    ) -> Option<&[SendMessageResultSuccess]> {
        let emulations = self.results.get(env_name)?;
        let first = emulations.trace_position_by_tx_lt.get(&first_tx_lt)?;
        let last = emulations.trace_position_by_tx_lt.get(&last_tx_lt)?;
        if first.trace_index != last.trace_index || first.tx_index > last.tx_index {
            return None;
        }

        let trace = emulations.messages.get(first.trace_index)?;
        trace.get(first.tx_index..=last.tx_index)
    }

    #[must_use]
    pub fn find_tx_by_lt(&self, lt: u64) -> Option<&SendMessageResultSuccess> {
        self.results
            .values()
            .flat_map(|result| result.messages.iter().flatten())
            .find(|res| res.transaction.lt == lt)
    }

    #[must_use]
    pub fn find_tx_logs(&self, lt: u64) -> Option<&str> {
        self.find_tx_by_lt(lt).map(|res| res.vm_log.as_ref())
    }

    #[must_use]
    pub fn find_tx_debug_logs(&self, lt: u64) -> Option<String> {
        self.find_tx_by_lt(lt).map(|res| {
            res.vm_log
                .lines()
                .filter(|line| line.starts_with("#DEBUG#:"))
                .collect::<Vec<_>>()
                .join("\n")
        })
    }

    #[must_use]
    pub fn find_tx_executor_logs(&self, lt: u64) -> Option<&str> {
        self.find_tx_by_lt(lt).map(|res| res.executor_logs.as_ref())
    }

    #[must_use]
    pub fn find_tx_missing_libraries(&self, lt: u64) -> Option<&FxHashSet<String>> {
        self.find_tx_by_lt(lt).map(|res| &res.missing_libraries)
    }

    #[must_use]
    pub fn find_failed_message(&self, diagnostic_id: u64) -> Option<&FailedSendMessageResult> {
        self.failed_messages()
            .find(|message| message.diagnostic_id == diagnostic_id)
    }

    fn emulations_mut(&mut self, env_name: &str) -> &mut Emulations {
        self.results
            .entry(env_name.to_owned())
            .or_insert_with(|| Emulations {
                name: env_name.to_owned(),
                messages: vec![],
                failed_messages: vec![],
                trace_position_by_tx_lt: FxHashMap::default(),
                trace_names: FxHashMap::default(),
                traces_hidden_from_ui: FxHashSet::default(),
                get_methods: vec![],
            })
    }
}

fn trace_root_lt_for(emulations: &Emulations, lt: u64) -> u64 {
    emulations
        .trace_position_by_tx_lt
        .get(&lt)
        .and_then(|position| emulations.messages.get(position.trace_index))
        .and_then(|trace| trace.first().map(|tx| tx.transaction.lt))
        .unwrap_or(lt)
}

fn split_send_message_results(
    message: &[SendMessageResult],
    next_failed_message_id: &mut u64,
) -> (Vec<SendMessageResultSuccess>, Vec<FailedSendMessageResult>) {
    let successful_messages = message
        .iter()
        .filter_map(|m| match m {
            SendMessageResult::Success(m) => Some(m),
            SendMessageResult::Error(_) => None,
        })
        .cloned()
        .collect::<Vec<_>>();
    let failed_messages = message
        .iter()
        .filter_map(|m| match m {
            SendMessageResult::Success(_) => None,
            SendMessageResult::Error(error) => {
                let diagnostic_id = *next_failed_message_id;
                *next_failed_message_id = diagnostic_id.saturating_add(1);
                Some(FailedSendMessageResult {
                    diagnostic_id,
                    error: error.error.clone(),
                    external_not_accepted: error.external_not_accepted,
                    code: error.code.clone(),
                    vm_log: error.vm_log.clone(),
                    vm_exit_code: error.vm_exit_code,
                    executor_logs: error.executor_logs.clone(),
                    missing_libraries: error.missing_libraries.clone(),
                })
            }
        })
        .collect::<Vec<_>>();

    (successful_messages, failed_messages)
}

fn recompute_trace_child_transactions(trace: &mut [SendMessageResultSuccess]) {
    let mut children_by_parent = FxHashMap::<u64, Vec<u64>>::default();

    for result in trace.iter() {
        if let Some(parent_lt) = result.parent_transaction {
            children_by_parent
                .entry(parent_lt)
                .or_default()
                .push(result.transaction.lt);
        }
    }

    for result in trace.iter_mut() {
        result.child_transactions = children_by_parent
            .remove(&result.transaction.lt)
            .unwrap_or_default();
    }
}

fn index_trace_transactions(emulations: &mut Emulations, trace_index: usize, tx_lts: &[u64]) {
    for (tx_index, tx_lt) in tx_lts.iter().copied().enumerate() {
        emulations.trace_position_by_tx_lt.insert(
            tx_lt,
            TracePosition {
                trace_index,
                tx_index,
            },
        );
    }
}

#[derive(Clone)]
pub struct PendingMessageStep {
    pub message: Cell,
    pub from: Option<IntAddr>,
    pub parent_lt: Option<u64>,
    pub send_mode: Option<u32>,
}

pub struct MessageCursor {
    pending: VecDeque<PendingMessageStep>,
    libs_owner: HashBytes,
    trace_index: Option<usize>,
}

pub struct MessageIterState {
    next_id: u64,
    cursors: FxHashMap<u64, MessageCursor>,
}

impl Default for MessageIterState {
    fn default() -> Self {
        Self::new()
    }
}

impl MessageIterState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_id: 1,
            cursors: FxHashMap::default(),
        }
    }

    #[must_use]
    pub fn insert_message_cursor(
        &mut self,
        message: Cell,
        from: Option<IntAddr>,
        libs_owner: HashBytes,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;

        self.cursors.insert(
            id,
            MessageCursor {
                pending: VecDeque::from([PendingMessageStep {
                    message,
                    from,
                    parent_lt: None,
                    send_mode: None,
                }]),
                libs_owner,
                trace_index: None,
            },
        );

        id
    }

    #[must_use]
    pub fn contains(&self, id: u64) -> bool {
        self.cursors.contains_key(&id)
    }

    #[must_use]
    pub fn is_done(&self, id: u64) -> bool {
        self.cursors
            .get(&id)
            .is_none_or(|cursor| cursor.pending.is_empty())
    }

    #[must_use]
    pub fn peek_next(&self, id: u64) -> Option<(PendingMessageStep, HashBytes)> {
        let cursor = self.cursors.get(&id)?;
        let pending = cursor.pending.front()?.clone();
        Some((pending, cursor.libs_owner))
    }

    pub fn advance(&mut self, id: u64) -> Option<()> {
        let cursor = self.cursors.get_mut(&id)?;
        cursor.pending.pop_front()?;
        Some(())
    }

    pub fn push_child_message(
        &mut self,
        id: u64,
        message: Cell,
        parent_lt: u64,
        send_mode: Option<u32>,
    ) -> Option<()> {
        let cursor = self.cursors.get_mut(&id)?;
        cursor.pending.push_back(PendingMessageStep {
            message,
            from: None,
            parent_lt: Some(parent_lt),
            send_mode,
        });
        Some(())
    }

    #[must_use]
    pub fn trace_index(&self, id: u64) -> Option<Option<usize>> {
        self.cursors.get(&id).map(|cursor| cursor.trace_index)
    }

    pub fn set_trace_index(&mut self, id: u64, trace_index: usize) -> Option<()> {
        let cursor = self.cursors.get_mut(&id)?;
        cursor.trace_index = Some(trace_index);
        Some(())
    }

    #[must_use]
    pub fn close(&mut self, id: u64) -> bool {
        self.cursors.remove(&id).is_some()
    }

    #[must_use]
    pub fn close_if_done(&mut self, id: u64) -> bool {
        if self.is_done(id) {
            return self.close(id);
        }

        false
    }
}

#[derive(Clone, Debug)]
pub struct Wallet {
    pub name: String,
    pub wallet: rston::Wallet,
    pub seqno: Option<u32>,
}

impl Wallet {
    pub fn seqno(&self, client: &TonApiClient) -> anyhow::Result<(u32, bool)> {
        client.get_wallet_seqno(&self.wallet.address.display_base64_url(true).to_string())
    }

    #[must_use]
    pub fn address(&self) -> StdAddr {
        self.wallet.address.clone()
    }
}

pub struct Env<'a> {
    pub config: &'a ActonConfig,
    pub project_root: PathBuf,
    pub abi: Option<Arc<ContractABI>>,
    pub source_map: Arc<SourceMap>,
    pub show_bodies: bool,
    pub default_log_level: ExecutorVerbosity,
    pub wallets: Option<&'a WalletsConfig>,
    pub open_wallets: BTreeMap<String, Wallet>,
    pub tonconnect: Option<TonConnectContext>,
    pub build_override: BTreeMap<String, Cell>, // contract name -> code
    pub explorer: Option<Explorer>,
    pub fork_net: Option<Network>,
    pub running_id: Arc<str>,
    pub execution_mode: ExecutionMode,
    /// The compiled code of the currently running test contract (for c3 in `run_continuation`).
    pub test_code: Option<Cell>,
}

pub struct Context<'a> {
    pub env: Env<'a>,

    pub io: IoContext,
    pub asserts: AssertsContext<'a>,
    pub chain: ChainContext<'a>,
    pub message_iters: MessageIterState,
    pub build: BuildContext<'a>,
    pub debug: DebugCtx<'a>,
    pub is_broadcasting: bool,
    pub network: Option<Network>,
    pub execution_started_at: i64,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ExecutionMode {
    Test,
    Script,
}

#[derive(Debug, Clone)]
pub struct IoContext {
    pub stdout_buffer: String,
    pub stderr_buffer: String,
    pub capture_output: bool,
    pub live_output: bool,
}

pub struct AssertsContext<'a> {
    pub assert_failure: &'a mut Option<AssertFailure>,
    pub expected_exit_code: &'a mut Option<i32>,
}

pub struct ChainContext<'a> {
    pub world_state: &'a mut WorldState,
    pub emulator: &'a mut Emulator,
    pub emulations: &'a mut EmulationsState,
}

pub struct BuildContext<'a> {
    pub build_cache: &'a mut BuildCache,
    pub file_build_cache: &'a mut FileBuildCache,
    pub known_addresses: &'a mut KnownAddresses,
    pub known_code_cells: &'a mut FxHashMap<HashBytes, String>,
    pub need_debug_info: bool,
    pub backtrace: Option<BacktraceMode>,
}

pub enum DebugCtx<'a> {
    Disabled,
    Enabled { inner: &'a mut ReplayerDebugSession },
}

impl Context<'_> {
    #[must_use]
    pub fn network(&self) -> Network {
        self.env
            .fork_net
            .as_ref()
            .or(self.network.as_ref())
            .unwrap_or(&Network::Testnet)
            .clone()
    }

    #[must_use]
    pub fn can_broadcast_to_network(&self) -> bool {
        self.env.execution_mode == ExecutionMode::Script && self.is_broadcasting
    }

    #[must_use]
    pub fn resolve_project_read_path(&self, path: &str) -> Option<PathBuf> {
        let path = self.resolve_project_relative_path(path)?;
        let project_root = dunce::canonicalize(&self.env.project_root).ok()?;
        let canonical_path = dunce::canonicalize(path).ok()?;
        canonical_path
            .starts_with(project_root)
            .then_some(canonical_path)
    }

    #[must_use]
    pub fn resolve_project_write_path(&self, path: &str) -> Option<PathBuf> {
        let path = self.resolve_project_relative_path(path)?;
        let project_root = dunce::canonicalize(&self.env.project_root).ok()?;

        if let Ok(canonical_path) = dunce::canonicalize(&path) {
            return canonical_path.starts_with(&project_root).then_some(path);
        }

        let parent = path.parent()?;
        let canonical_parent = dunce::canonicalize(parent).ok()?;
        canonical_parent.starts_with(&project_root).then_some(path)
    }

    fn resolve_project_relative_path(&self, path: &str) -> Option<PathBuf> {
        let mut relative_path = PathBuf::new();
        for component in Path::new(path).components() {
            match component {
                Component::CurDir => {}
                Component::Normal(part) => relative_path.push(part),
                Component::ParentDir => {
                    if !relative_path.pop() {
                        return None;
                    }
                }
                Component::Prefix(_) | Component::RootDir => return None,
            }
        }

        Some(self.env.project_root.join(relative_path))
    }
}

impl Env<'_> {
    #[must_use]
    pub fn find_contract(&self, name: &str) -> Option<ContractConfig> {
        let contracts = self.config.contracts.clone()?.contracts;
        contracts.get(name).cloned()
    }

    #[must_use]
    pub fn find_wallet_by_address(&self, addr: &StdAddr) -> Option<Wallet> {
        let found = self
            .open_wallets
            .iter()
            .find(|(_, wallet)| &wallet.address() == addr)?;

        Some(found.1.clone())
    }

    #[must_use]
    pub fn find_tonconnect_by_address(&self, addr: &StdAddr) -> Option<&TonConnectContext> {
        self.tonconnect
            .as_ref()
            .filter(|tonconnect| tonconnect.wallet.address == *addr)
    }

    #[must_use]
    pub fn find_wallet(&self, name: &str) -> Option<&config::WalletConfig> {
        self.wallets?.wallets.get(name)
    }
}

impl AssertsContext<'_> {
    pub fn fail(&mut self, message: String) {
        *self.assert_failure = Some(AssertFailure::Fail(FailAssertFailure {
            message: Some(message),
            location: None,
        }));
    }
}

impl ChainContext<'_> {
    #[must_use]
    pub fn build_libs(&self, owner: &IntAddr) -> Dict<HashBytes, LibDescr> {
        let std_address = owner.as_std().expect("VarAddr is unexpected");
        self.build_libs_with_hash_owner(&std_address.address)
    }

    #[must_use]
    pub fn build_libs_with_hash_owner(&self, owner: &HashBytes) -> Dict<HashBytes, LibDescr> {
        let mut libs = Dict::<HashBytes, LibDescr>::new();
        for (hash, lib) in self.world_state.libs() {
            let mut publishers = Dict::new();
            publishers.add(owner, ()).ok();

            libs.add(
                hash,
                LibDescr {
                    lib: lib.clone(),
                    publishers,
                },
            )
            .ok();
        }
        libs
    }
}

impl<'a> DebugCtx<'a> {
    pub const fn new(inner: &'a mut ReplayerDebugSession) -> DebugCtx<'a> {
        DebugCtx::Enabled { inner }
    }

    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        matches!(self, DebugCtx::Enabled { .. })
    }

    fn session(&mut self) -> &mut ReplayerDebugSession {
        match self {
            DebugCtx::Enabled { inner: ctx, .. } => ctx,
            DebugCtx::Disabled => {
                panic!("Debug context accessed from non debug context");
            }
        }
    }

    pub fn process_incoming_requests(&mut self, terminate_at_end: bool) -> anyhow::Result<bool> {
        self.session().process_incoming_requests(terminate_at_end)
    }

    #[must_use]
    pub fn need_to_stop_child_thread_on_start(&mut self) -> bool {
        self.session().need_to_stop_child_thread_on_start()
    }

    pub fn begin_child_context(&mut self, spec: ChildDebugContextSpec) -> anyhow::Result<bool> {
        self.session().begin_child_context(spec)
    }

    pub fn finish_child_context(&mut self, thread_id: i64) -> anyhow::Result<()> {
        self.session().finish_child_context(thread_id)
    }

    pub fn step(&mut self, mode: StepMode) -> bool {
        self.session().step(mode)
    }

    #[must_use]
    pub fn active_context_is_terminated(&mut self) -> bool {
        self.session().active_context_is_terminated()
    }

    #[must_use]
    pub fn performing_step(&mut self) -> Option<StepMode> {
        self.session().performing_step()
    }
}

pub(crate) fn to_cell<T: Store + ?Sized>(obj: &T) -> Cell {
    let mut builder = CellBuilder::new();
    obj.store_into(&mut builder, Cell::empty_context())
        .expect("Failed to store data into cell builder");
    builder.build().expect("Failed to build cell from builder")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_hash(byte: u8) -> HashBytes {
        HashBytes([byte; 32])
    }

    #[test]
    fn build_cache_matches_library_reference_to_real_code_hash() {
        let mut code_builder = CellBuilder::new();
        code_builder.store_uint(0xcafe, 16).unwrap();
        let code = code_builder.build().unwrap();
        let library_reference = CellBuilder::build_library(code.repr_hash());

        let mut cache = BuildCache::new();
        let path = PathBuf::from("w5/contracts/WalletV5.tolk");
        cache.built.insert(
            path.clone(),
            CompilationResult {
                name: "WalletV5".to_owned(),
                display_name: "WalletV5".to_owned(),
                code_boc64: String::new(),
                code_hash: *code.repr_hash(),
                source_map: Arc::new(SourceMap::default()),
                abi: None,
            },
        );

        let resolved = cache
            .result_for_code(&Some(library_reference))
            .expect("library reference should resolve to compiled code");

        assert_eq!(resolved.0, path);
    }

    #[test]
    fn message_iter_peek_does_not_consume_until_advanced() {
        let mut state = MessageIterState::new();
        let root = Cell::default();
        let cursor_id = state.insert_message_cursor(root.clone(), None, dummy_hash(1));

        let (first_peek, first_owner) = state.peek_next(cursor_id).expect("cursor must be present");
        assert_eq!(first_owner, dummy_hash(1));
        assert_eq!(first_peek.parent_lt, None);
        assert_eq!(first_peek.message, root);
        assert!(!state.is_done(cursor_id));

        let (second_peek, second_owner) = state.peek_next(cursor_id).expect("peek must be stable");
        assert_eq!(second_owner, dummy_hash(1));
        assert_eq!(second_peek.parent_lt, None);
        assert_eq!(second_peek.message, root);

        state
            .advance(cursor_id)
            .expect("advance must consume the step");
        assert!(state.is_done(cursor_id));
    }

    #[test]
    fn message_iter_close_if_done_removes_exhausted_cursor() {
        let mut state = MessageIterState::new();
        let cursor_id = state.insert_message_cursor(Cell::default(), None, dummy_hash(2));

        assert!(state.contains(cursor_id));
        assert!(!state.close_if_done(cursor_id));
        assert!(state.contains(cursor_id));

        state
            .advance(cursor_id)
            .expect("advance must drain the only step");
        assert!(state.close_if_done(cursor_id));
        assert!(!state.contains(cursor_id));
        assert!(state.is_done(cursor_id));
    }

    #[test]
    fn message_iter_accepts_children_after_root_step_is_consumed() {
        let mut state = MessageIterState::new();
        let child = Cell::default();
        let cursor_id = state.insert_message_cursor(Cell::default(), None, dummy_hash(3));

        state.advance(cursor_id).expect("advance must consume root");
        assert!(state.is_done(cursor_id));

        state
            .push_child_message(cursor_id, child.clone(), 777, Some(1))
            .expect("cursor should accept child messages while still open");

        let (pending, owner) = state
            .peek_next(cursor_id)
            .expect("child must become pending");
        assert_eq!(owner, dummy_hash(3));
        assert_eq!(pending.parent_lt, Some(777));
        assert_eq!(pending.send_mode, Some(1));
        assert_eq!(pending.message, child);
        assert!(!state.is_done(cursor_id));
    }
}
