use crate::commands::common::error_fmt;
use crate::contract_interface::is_boc_path;
use crate::contract_interface::{
    compile_optional_contract_interface_with_cache, read_precompiled_boc,
};
use crate::file_build_cache::FileBuildCache;
use crate::stdlib;
use acton_config::color::OwoColorize;
use acton_config::config::{
    ActonConfig, ContractConfig, ContractDependency, DependencyKind,
    project_root as configured_project_root,
};
use anyhow::anyhow;
use heck::ToLowerCamelCase;
use log::debug;
use rston::boc::Boc;
use serde_json::json;
use source_artifact::{SourceArtifactDebugInfo, save_source_artifact};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tolk_compiler::SourceMap;
use tolk_compiler::abi::ContractABI;

mod dep_graph;
mod source_artifact;

#[derive(Debug, Default)]
pub struct BuildCommandOptions {
    pub contract_id: Option<String>,
    pub clear_cache: bool,
    pub graph_output: Option<String>,
    pub out_dir: Option<String>,
    pub gen_dir: Option<String>,
    pub output_abi: Option<String>,
    /// CLI-selected `BoC` export directory; relative paths resolve from cwd and override the build config default.
    pub output_boc: Option<String>,
    pub output_fift: Option<String>,
    pub output_sources: Option<String>,
    pub show_info: bool,
    pub quiet_no_contracts: bool,
}

pub(crate) fn contract_compilation_order(
    contracts: &BTreeMap<String, ContractConfig>,
) -> anyhow::Result<Vec<String>> {
    let flatten_contracts = contracts.iter().collect::<Vec<_>>();
    dep_graph::build_dependency_graph(&flatten_contracts)
}

/// Order one contract's dependency closure without validating unrelated contracts.
/// Runtime `build()` uses this to prepare only the code requested by a script.
pub(crate) fn contract_dependency_order(
    target: &str,
    contracts: &BTreeMap<String, ContractConfig>,
) -> anyhow::Result<Vec<String>> {
    contract_compilation_order_for_targets(contracts, &[target])
}

/// Order a set of roots and their transitive dependencies using the build graph.
/// Other project contracts need not be built.
pub(crate) fn contract_compilation_order_for_targets(
    contracts: &BTreeMap<String, ContractConfig>,
    targets: &[&str],
) -> anyhow::Result<Vec<String>> {
    let mut selected = HashSet::new();
    for &target in targets {
        selected.insert(target.to_owned());
        selected.extend(dep_graph::collect_dependencies_for_contract(
            target, contracts,
        )?);
    }
    let contracts = contracts
        .iter()
        .filter(|(id, _)| selected.contains(*id))
        .collect::<Vec<_>>();

    dep_graph::build_dependency_graph(&contracts)
}

pub fn build_cmd(options: BuildCommandOptions) -> anyhow::Result<()> {
    let BuildCommandOptions {
        contract_id,
        clear_cache,
        graph_output,
        out_dir,
        gen_dir,
        output_abi,
        output_boc,
        output_fift,
        output_sources,
        show_info,
        quiet_no_contracts,
    } = options;

    let project_root = configured_project_root();
    stdlib::ensure_latest(project_root)?;

    // Prime native TVM codepage 0 with debug opcodes before any non-debug build
    // can freeze the process-wide singleton in no-debug mode.
    tolk_compiler::prime_debug_cp0()?;

    if clear_cache {
        let mut file_cache = FileBuildCache::new(None)?;
        file_cache.clear()?;
        println!("  {} Cache cleared", "✓".green().bold());
    }

    println!("   {} contracts", "Compiling".green().bold());

    let config = ActonConfig::load()?;
    let out_dir = resolve_build_output_dir(
        out_dir,
        config
            .build
            .as_ref()
            .and_then(|build| non_empty_path(build.out_dir.clone())),
        "build",
        project_root,
    );
    let gen_dir = resolve_build_output_dir(
        gen_dir,
        config
            .build
            .as_ref()
            .and_then(|build| non_empty_path(build.gen_dir.clone())),
        "gen",
        project_root,
    );
    let output_abi_dir = resolve_build_output_dir(
        output_abi,
        config
            .build
            .as_ref()
            .and_then(|build| non_empty_path(build.output_abi.clone())),
        "build/abi",
        project_root,
    );
    let output_boc_dir = resolve_optional_build_output_dir(
        output_boc,
        config
            .build
            .as_ref()
            .and_then(|build| non_empty_path(build.output_boc.clone())),
        project_root,
    );
    let output_fift_dir = resolve_optional_build_output_dir(
        output_fift,
        config
            .build
            .as_ref()
            .and_then(|build| non_empty_path(build.output_fift.clone())),
        project_root,
    );
    let output_sources_dir = resolve_optional_build_output_dir(
        output_sources,
        config
            .build
            .as_ref()
            .and_then(|build| non_empty_path(build.output_sources.clone())),
        project_root,
    );

    if !out_dir.exists() {
        fs::create_dir_all(&out_dir)?;
    }

    let Some(contracts) = config.contracts() else {
        if !quiet_no_contracts {
            println!(
                "No contracts section found in Acton.toml. Add at least one contract.
To add a contract add the following section to Acton.toml:

[contracts.MyContract]
display-name = \"MyContract\"
src = \"contracts/MyContract.tolk\"
depends = []

See https://ton-blockchain.github.io/acton/docs/building/reference#contracts-section for more information"
            );
        }
        return Ok(());
    };

    if contracts.is_empty() {
        if !quiet_no_contracts {
            println!("No contracts to build.");
        }
        return Ok(());
    }

    if let Some(filter) = &contract_id
        && !contracts.iter().any(|(key, _)| key == filter)
    {
        anyhow::bail!(error_fmt::contract_not_found(&config, filter))
    }

    let mut file_cache = FileBuildCache::new(None)?;
    let mut error_count = 0;
    let total_start = Instant::now();

    let compilation_order = contract_compilation_order(contracts)?;
    debug!("Compilation order: {compilation_order:?}");

    let filtered_compilation_order = if let Some(filter) = &contract_id {
        dep_graph::filter_compilation_order_for_contract(filter, &compilation_order, contracts)?
    } else {
        compilation_order
    };
    let filtered_contracts = filtered_compilation_order
        .iter()
        .cloned()
        .collect::<HashSet<_>>();

    debug!("Build next contracts: {filtered_compilation_order:?}");

    if let Some(graph_path) = &graph_output {
        let output_path = if graph_path.is_empty() {
            "deps.dot"
        } else {
            graph_path
        };
        dep_graph::generate_dependency_graph_dot(
            &filtered_compilation_order,
            contracts,
            output_path,
        )?;
    }

    let mut compiled_contracts: HashMap<String, String> = HashMap::new();
    let mut rebuilt_contracts: HashSet<String> = HashSet::new();
    let mut compile_errors = BTreeMap::new();
    let mut artifact_errors = BTreeMap::<String, Vec<String>>::new();
    let mut build_info = Vec::new();
    let with_debug_info = output_sources_dir.is_some();

    for parent_contract in filtered_compilation_order {
        let Some(contract_config) = contracts.get(&parent_contract) else {
            continue;
        };
        let contract_path = contract_config.absolute_source_path(project_root);
        let contract_source_key = contract_path.to_string_lossy().to_string();
        let contract_source_display = contract_config.src.as_str();

        let dependency_files_changed = generate_dependency_files(
            &parent_contract,
            contract_config,
            &compiled_contracts,
            &compile_errors,
            &config,
            &gen_dir,
            project_root,
        )?;
        let dependency_rebuilt =
            has_rebuilt_contract_dependency(contract_config, &rebuilt_contracts);
        let force_recompile = dependency_files_changed || dependency_rebuilt;

        let processed_contract = match process_contract(
            &mut file_cache,
            &parent_contract,
            contract_config,
            contract_source_display,
            &contract_source_key,
            &contract_path,
            &config,
            project_root,
            with_debug_info,
            output_fift_dir.is_some(),
            force_recompile,
        ) {
            Ok(processed_contract) => processed_contract,
            Err(err) => {
                error_count += 1;
                compile_errors.insert(parent_contract.clone(), err);
                continue;
            }
        };
        let ProcessedContract {
            code_boc64,
            code_hash,
            fift_code,
            abi,
            source_map,
            debug_info,
            compiled_from_source,
        } = processed_contract;

        compiled_contracts.insert(parent_contract.clone(), code_boc64.clone());
        if compiled_from_source {
            rebuilt_contracts.insert(parent_contract.clone());
        }

        // In a targeted build (`acton build Order`), dependents such as `Multisig`
        // are intentionally not recompiled. Still, their generated dependency
        // helpers (`gen/Order.code.tolk`) must be refreshed from the new BoC so
        // `library_ref` / embedded-code helpers do not stay stale.
        if contract_id.is_some()
            && let Err(err) = generate_reverse_dependency_files(
                &parent_contract,
                ReverseDependencyFilesContext {
                    compiled_contracts: &compiled_contracts,
                    failed_contracts: &compile_errors,
                    acton_config: &config,
                    contracts,
                    filtered_contracts: &filtered_contracts,
                    gen_dir: &gen_dir,
                    project_root,
                },
            )
        {
            record_contract_error(&mut artifact_errors, &parent_contract, err);
            error_count += 1;
        }

        if show_info {
            build_info.push((
                contract_config.display_name(&parent_contract).to_owned(),
                code_boc64.clone(),
                code_hash.clone(),
            ));
        }

        if let Err(err) = save_build_artifact(
            project_root,
            &out_dir,
            &parent_contract,
            &code_boc64,
            &code_hash,
        ) {
            record_contract_error(&mut artifact_errors, &parent_contract, err);
            error_count += 1;
        }

        if let Some(output_path) = contract_config
            .output
            .as_deref()
            .filter(|path| !path.is_empty())
            && let Err(err) = save_boc_file(
                project_root,
                &resolve_project_config_path(project_root, output_path),
                &code_boc64,
            )
        {
            record_contract_error(&mut artifact_errors, &parent_contract, err);
            error_count += 1;
        }

        if let Some(output_boc_dir) = &output_boc_dir
            && let Err(err) = save_boc_file(
                project_root,
                &contract_artifact_path(output_boc_dir, &parent_contract, "boc"),
                &code_boc64,
            )
        {
            record_contract_error(&mut artifact_errors, &parent_contract, err);
            error_count += 1;
        }

        if let Some(abi) = &abi
            && let Err(err) = save_abi_file(project_root, &output_abi_dir, &parent_contract, abi)
        {
            record_contract_error(&mut artifact_errors, &parent_contract, err);
            error_count += 1;
        }

        if let Some(output_fift_dir) = &output_fift_dir
            && let Some(fift_code) = &fift_code
            && let Err(err) =
                save_fift_file(project_root, output_fift_dir, &parent_contract, fift_code)
        {
            record_contract_error(&mut artifact_errors, &parent_contract, err);
            error_count += 1;
        }

        if let Some(output_sources_dir) = &output_sources_dir
            && !is_boc_path(&contract_path)
            && let Err(err) = save_source_artifact(
                project_root,
                output_sources_dir,
                &parent_contract,
                contract_config,
                &contract_path,
                &code_hash,
                source_map.as_ref(),
                debug_info.as_ref(),
                abi.as_ref(),
                &config,
            )
        {
            record_contract_error(&mut artifact_errors, &parent_contract, err);
            error_count += 1;
        }
    }

    let total_elapsed = total_start.elapsed();

    if error_count == 0 {
        println!("    {} in {:?}", "Finished".green().bold(), total_elapsed);

        if !build_info.is_empty() {
            for (name, code, hash) in build_info {
                println!();
                println!("   {} of {}", "Artifacts".green().bold(), name);
                println!("        {} {}", "Code".cyan(), code.dimmed());
                println!("        {} {}", "Hash".cyan(), format!("0x{hash}").dimmed());
            }
        }

        Ok(())
    } else {
        let mut summary_errors = BTreeMap::<String, Vec<String>>::new();

        for (contract, err) in compile_errors {
            summary_errors
                .entry(contract)
                .or_default()
                .push(err.to_string());
        }

        for (contract, errors) in artifact_errors {
            summary_errors.entry(contract).or_default().extend(errors);
        }

        let mut whole_error = String::new();

        for (contract, errors) in summary_errors {
            whole_error += format!("In {}:\n\n", contract.yellow()).as_str();
            whole_error += errors.join("\n\n").as_str();
            whole_error.push('\n');
        }

        whole_error.push_str(
            format!(
                "{} with {} error{}",
                "Build failed".red(),
                error_count,
                if error_count == 1 { "" } else { "s" }
            )
            .as_str(),
        );

        Err(anyhow!(whole_error))
    }
}

fn record_contract_error(
    contract_errors: &mut BTreeMap<String, Vec<String>>,
    contract: &str,
    error: anyhow::Error,
) {
    contract_errors
        .entry(contract.to_string())
        .or_default()
        .push(error.to_string());
}

fn has_rebuilt_contract_dependency(
    config: &ContractConfig,
    rebuilt_contracts: &HashSet<String>,
) -> bool {
    config.depends.as_ref().is_some_and(|depends| {
        depends
            .iter()
            .any(|dependency| rebuilt_contracts.contains(dependency.name()))
    })
}

struct ProcessedContract {
    code_boc64: String,
    code_hash: String,
    fift_code: Option<String>,
    abi: Option<ContractABI>,
    source_map: Option<SourceMap>,
    debug_info: Option<SourceArtifactDebugInfo>,
    compiled_from_source: bool,
}

#[allow(clippy::too_many_arguments)]
fn process_contract(
    file_cache: &mut FileBuildCache,
    contract_id: &str,
    contract_config: &ContractConfig,
    contract_src_display: &str,
    contract_cache_key: &str,
    contract_path: &Path,
    acton_config: &ActonConfig,
    project_root: &Path,
    with_debug_info: bool,
    with_fift: bool,
    force_recompile: bool,
) -> anyhow::Result<ProcessedContract> {
    if is_boc_path(contract_path) {
        debug!("Loading BoC file: {}", contract_path.display());
        let precompiled = read_precompiled_boc(contract_path, contract_src_display)?;
        let abi = compile_optional_contract_interface_with_cache(
            acton_config,
            project_root,
            contract_id,
            contract_config,
            Some(file_cache),
        )?
        .map(|interface| interface.abi);
        return Ok(ProcessedContract {
            code_boc64: precompiled.code_boc64,
            code_hash: precompiled.code_hash.to_string(),
            fift_code: None,
            abi,
            source_map: None,
            debug_info: None,
            compiled_from_source: false,
        });
    }

    let cached_result = if force_recompile {
        debug!("Cache bypass for '{contract_cache_key}' because dependency changed");
        None
    } else {
        file_cache.get(contract_cache_key, with_debug_info, with_fift, false)
    };

    if let Some(cached_result) = cached_result {
        debug!("Cache hit, use cached result for '{contract_cache_key}'");
        let debug_info = SourceArtifactDebugInfo::from_compiler_result(
            &cached_result.code_boc64,
            cached_result.symbol_types_json,
            cached_result.debug_marks_json,
            cached_result.debug_marks_base64,
        );
        return Ok(ProcessedContract {
            code_boc64: cached_result.code_boc64,
            code_hash: cached_result.code_hash_hex,
            fift_code: cached_result.fift_code,
            abi: cached_result.abi,
            source_map: cached_result.source_map,
            debug_info,
            compiled_from_source: false,
        });
    }

    debug!("Cache miss, recompile '{}'", contract_path.display());
    let compile_start = Instant::now();
    let display_name = contract_config.display_name(contract_id);
    println!("   {} {}", "Compiling".green().bold(), display_name);

    let mappings = acton_config.mappings();
    let compiler = tolk_compiler::Compiler::new().with_mappings(&mappings);
    let compilation_result = compiler.compile(contract_path, with_debug_info);
    let compile_time = compile_start.elapsed();

    match compilation_result {
        tolk_compiler::CompilerResult::Success(result) => {
            if let Err(e) = file_cache.put(
                contract_cache_key,
                &result,
                with_debug_info,
                with_fift,
                false,
            ) {
                eprintln!("Warning: Failed to cache compilation result for {display_name}: {e}");
            }

            println!("    {} in {:?}", "Finished".green(), compile_time);

            let debug_info = SourceArtifactDebugInfo::from_compiler_result(
                &result.code_boc64,
                result.symbol_types_json,
                result.debug_marks_json,
                result.debug_marks_base64,
            );

            Ok(ProcessedContract {
                code_boc64: result.code_boc64,
                code_hash: result.code_hash_hex,
                fift_code: with_fift.then_some(result.fift_code),
                abi: result.abi,
                source_map: result.source_map,
                debug_info,
                compiled_from_source: true,
            })
        }
        tolk_compiler::CompilerResult::Error(error) => {
            let message = rewrite_compiler_error_paths_for_display(
                &error.message,
                contract_src_display,
                contract_path,
            );
            anyhow::bail!(message);
        }
    }
}

fn save_boc_file(project_root: &Path, output_path: &Path, code_boc64: &str) -> anyhow::Result<()> {
    let display_path = output_path
        .strip_prefix(project_root)
        .unwrap_or(output_path);
    if let Some(parent_dir) = output_path.parent()
        && let Err(err) = fs::create_dir_all(parent_dir)
    {
        anyhow::bail!(
            "Failed to create directory for BoC file {}: {}",
            display_path.parent().unwrap_or(parent_dir).display(),
            err
        );
    }

    let code = Boc::decode_base64(code_boc64)?;
    fs::write(output_path, Boc::encode(code)).map_err(|err| {
        anyhow!(
            "Failed to save BoC file {}: {}",
            display_path.display(),
            err
        )
    })?;

    Ok(())
}

fn save_build_artifact(
    project_root: &Path,
    out_dir: &Path,
    contract_key: &str,
    code_boc64: &str,
    code_hash: &str,
) -> anyhow::Result<()> {
    let json_data = json!({
        "code_boc64": code_boc64,
        "hash": code_hash
    });

    let path = contract_artifact_path(out_dir, contract_key, "json");
    if let Some(parent_dir) = path.parent()
        && let Err(err) = fs::create_dir_all(parent_dir)
    {
        anyhow::bail!(
            "Failed to create directory for build artifact file {}: {}",
            parent_dir.display(),
            err
        );
    }

    let display_path = path.strip_prefix(project_root).unwrap_or(&path);
    fs::write(&path, serde_json::to_string_pretty(&json_data)?).map_err(|err| {
        anyhow!(
            "Failed to save build artifact file {}: {}",
            display_path.display(),
            err
        )
    })?;

    Ok(())
}

fn save_abi_file(
    project_root: &Path,
    output_abi_dir: &Path,
    contract_key: &str,
    abi: &ContractABI,
) -> anyhow::Result<()> {
    let path = contract_artifact_path(output_abi_dir, contract_key, "json");

    if let Some(parent_dir) = path.parent()
        && let Err(err) = fs::create_dir_all(parent_dir)
    {
        anyhow::bail!(
            "Failed to create directory for ABI file {}: {}",
            parent_dir.display(),
            err
        );
    }

    let display_path = path.strip_prefix(project_root).unwrap_or(&path);
    fs::write(&path, serde_json::to_string_pretty(abi)?).map_err(|err| {
        anyhow!(
            "Failed to save ABI file {}: {}",
            display_path.display(),
            err
        )
    })?;

    Ok(())
}

fn save_fift_file(
    project_root: &Path,
    output_fift_dir: &Path,
    contract_key: &str,
    fift_code: &str,
) -> anyhow::Result<()> {
    let path = contract_artifact_path(output_fift_dir, contract_key, "fif");

    if let Some(parent_dir) = path.parent()
        && let Err(err) = fs::create_dir_all(parent_dir)
    {
        anyhow::bail!(
            "Failed to create directory for Fift file {}: {}",
            parent_dir.display(),
            err
        );
    }

    let display_path = path.strip_prefix(project_root).unwrap_or(&path);
    fs::write(&path, fift_code).map_err(|err| {
        anyhow!(
            "Failed to save Fift file {}: {}",
            display_path.display(),
            err
        )
    })?;

    Ok(())
}

pub(super) fn contract_artifact_path(
    output_dir: &Path,
    contract_key: &str,
    extension: &str,
) -> PathBuf {
    let filename = format!("{contract_key}.{extension}");
    output_dir.join(filename)
}

pub(crate) fn generate_dependency_files(
    parent_contract: &str,
    config: &ContractConfig,
    compiled_contracts: &HashMap<String, String>, // contract_name -> boc_base64
    failed_contracts: &BTreeMap<String, anyhow::Error>,
    acton_config: &ActonConfig,
    gen_dir: &Path,
    project_root: &Path,
) -> anyhow::Result<bool> {
    let Some(depends) = &config.depends else {
        return Ok(false);
    };
    if depends.is_empty() {
        return Ok(false);
    }

    let mut any_changed = false;
    for dep in depends {
        any_changed |= generate_single_dependency_file(
            parent_contract,
            dep,
            compiled_contracts,
            failed_contracts,
            acton_config,
            gen_dir,
            project_root,
        )?;
    }

    Ok(any_changed)
}

struct ReverseDependencyFilesContext<'a> {
    compiled_contracts: &'a HashMap<String, String>,
    failed_contracts: &'a BTreeMap<String, anyhow::Error>,
    acton_config: &'a ActonConfig,
    contracts: &'a BTreeMap<String, ContractConfig>,
    filtered_contracts: &'a HashSet<String>,
    gen_dir: &'a Path,
    project_root: &'a Path,
}

fn generate_reverse_dependency_files(
    dependency_contract: &str,
    context: ReverseDependencyFilesContext<'_>,
) -> anyhow::Result<bool> {
    let mut any_changed = false;
    for (parent_contract, parent_config) in context.contracts {
        // Forward dependency generation already runs for contracts in the
        // current build set. This reverse pass is only for parents omitted by
        // the target filter, e.g. `acton build Order` updating Multisig's
        // `gen/Order.code.tolk` without building Multisig itself.
        if context.filtered_contracts.contains(parent_contract) {
            continue;
        }

        let Some(depends) = &parent_config.depends else {
            continue;
        };

        for dependency in depends {
            if dependency.name() == dependency_contract {
                any_changed |= generate_single_dependency_file(
                    parent_contract,
                    dependency,
                    context.compiled_contracts,
                    context.failed_contracts,
                    context.acton_config,
                    context.gen_dir,
                    context.project_root,
                )?;
            }
        }
    }

    Ok(any_changed)
}

fn create_gen_dir(gen_dir: &Path) -> anyhow::Result<()> {
    if !gen_dir.exists() {
        fs::create_dir_all(gen_dir)?;
    }
    Ok(())
}

fn generate_single_dependency_file(
    parent_contract: &str,
    dependency: &ContractDependency,
    compiled_contracts: &HashMap<String, String>,
    failed_contracts: &BTreeMap<String, anyhow::Error>,
    acton_config: &ActonConfig,
    gen_dir: &Path,
    project_root: &Path,
) -> anyhow::Result<bool> {
    create_gen_dir(gen_dir)?;
    let dependency_contract = dependency.name();

    if failed_contracts.get(dependency_contract).is_some() {
        // contract depends on other contract with compilation error, don't do anything
        return Ok(false);
    }

    let boc_base64 = compiled_contracts.get(dependency_contract).ok_or_else(|| {
        anyhow!(
            "[INTERNAL ERROR] Dependency '{dependency_contract}' must be compiled before '{parent_contract}'"
        )
    })?;

    let func_name = dependency.compiled_code_function().map_or_else(
        || format_valid_function_name(dependency_contract),
        ToString::to_string,
    );

    let dep_kind = dependency.kind();
    debug!("Generating dependency file for '{dependency_contract}' with kind {dep_kind:?}");
    let content = generate_tolk_dependency_content(
        &func_name,
        boc_base64,
        dependency_contract,
        dep_kind,
        acton_config,
    );

    let output_path = if let Some(output_path) = dependency.compiled_code_out_path() {
        resolve_project_config_path(project_root, output_path)
    } else {
        gen_dir.join(format!("{dependency_contract}.code.tolk"))
    };
    let dir = output_path.parent();

    if let Some(dir) = dir {
        fs::create_dir_all(dir)?;
    }

    if fs::read_to_string(&output_path).is_ok_and(|existing| existing == content) {
        return Ok(false);
    }

    fs::write(output_path, content)?;

    Ok(true)
}

fn non_empty_path(path: Option<String>) -> Option<String> {
    path.filter(|value| !value.is_empty())
}

fn rewrite_compiler_error_paths_for_display(
    message: &str,
    contract_src: &str,
    contract_path: &Path,
) -> String {
    if Path::new(contract_src).is_absolute() || !message.contains("Failed to locate ") {
        return message.to_string();
    }

    let absolute_contract_path = contract_path.to_string_lossy();
    let absolute_prefix = format!("Failed to locate {absolute_contract_path}");
    let relative_prefix = format!("Failed to locate {contract_src}");

    if message.contains(&absolute_prefix) {
        message.replacen(&absolute_prefix, &relative_prefix, 1)
    } else {
        message.to_string()
    }
}

pub(crate) fn resolve_build_output_dir(
    cli_path: Option<String>,
    config_path: Option<String>,
    default_dir: &str,
    project_root: &Path,
) -> PathBuf {
    if let Some(cli_path) = non_empty_path(cli_path) {
        return PathBuf::from(cli_path);
    }
    if let Some(config_path) = non_empty_path(config_path) {
        return resolve_project_config_path(project_root, &config_path);
    }
    project_root.join(default_dir)
}

fn resolve_optional_build_output_dir(
    cli_path: Option<String>,
    config_path: Option<String>,
    project_root: &Path,
) -> Option<PathBuf> {
    if let Some(cli_path) = non_empty_path(cli_path) {
        return Some(PathBuf::from(cli_path));
    }
    non_empty_path(config_path)
        .map(|config_path| resolve_project_config_path(project_root, &config_path))
}

fn resolve_project_config_path(project_root: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        project_root.join(path)
    }
}

fn format_valid_function_name(dependency_key: &str) -> String {
    let mut name = dependency_key.replace(['-', '.', ' '], "_");

    if !name.chars().next().unwrap_or(' ').is_alphabetic() {
        name = format!("contract_{name}");
    }

    name = name.to_lower_camel_case();

    format!("{name}CompiledCode")
}

fn generate_tolk_dependency_content(
    func_name: &str,
    boc_base64: &str,
    dependency_key: &str,
    kind: DependencyKind,
    acton_config: &ActonConfig,
) -> String {
    let asm_code = match kind {
        DependencyKind::EmbedCode => {
            format!("    \"{boc_base64}\" base64>B B>boc PUSHREF")
        }
        DependencyKind::LibraryRef => {
            format!(
                "    \"{boc_base64}\" base64>B B>boc hashu <b 2 8 u, swap 256 u, b>spec PUSHREF"
            )
        }
    };

    let license_header = if let Some(license) = &acton_config.package.license {
        format!("// SPDX-License-Identifier: {license}\n")
    } else {
        String::new()
    };

    let contract = acton_config
        .get_contract(dependency_key)
        .cloned()
        .unwrap_or_default();
    let contract_path = contract.src;

    format!(
        "{license_header}// Auto-generated dependency code for contract '{dependency_key}'
// Provides compiled BoC data for the '{dependency_key}' contract
//
// This file is automatically generated by 'acton build'
// Do not edit manually — changes will be overwritten

/// Returns `{dependency_key}`'s code as a cell.
///
/// - Contract: `{dependency_key}`
/// - Path: `{contract_path}`
///
/// # Safety
///
/// This function always returns the correct cell with the contract code.
@pure
fun {func_name}(): cell asm \"\"\"
{asm_code}
\"\"\"
"
    )
}
