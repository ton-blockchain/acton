use std::env;
use std::fs::OpenOptions;
use std::io::Write;

use anyhow::{Context, Result};
use clap::Args;
use jiff::{SignedDuration, Timestamp};

const CI_ENV: &str = "CI";

pub(crate) const DEFAULT_LAST_ACCESSED_DELETE_AFTER_DAYS: i64 = 2;
pub(crate) const DEFAULT_CREATED_DELETE_AFTER_DAYS: i64 = 3;

#[derive(Args, Debug, Clone, Copy)]
pub(crate) struct CacheCleanupOptions {
    #[arg(
        long = "dry-run",
        num_args = 0..=1,
        default_missing_value = "true",
        value_name = "BOOL",
        help = "Show which cache entries would be deleted without deleting them. Defaults to `true` outside CI and `false` in CI when omitted"
    )]
    pub(crate) dry_run: Option<bool>,

    #[arg(
        long = "summary",
        help = "Append a Markdown cleanup report to GITHUB_STEP_SUMMARY even outside CI. Enabled by default in CI"
    )]
    pub(crate) summary: bool,

    #[arg(
        long = "last-accessed-days",
        value_name = "DAYS",
        default_value_t = DEFAULT_LAST_ACCESSED_DELETE_AFTER_DAYS,
        value_parser = clap::value_parser!(i64).range(1..),
        help = "Delete entries if `last_accessed_at` is older than this many days"
    )]
    pub(crate) last_accessed_days: i64,

    #[arg(
        long = "created-days",
        value_name = "DAYS",
        default_value_t = DEFAULT_CREATED_DELETE_AFTER_DAYS,
        value_parser = clap::value_parser!(i64).range(1..),
        help = "Delete entries if `last_accessed_at` is missing and `created_at` is older than this many days"
    )]
    pub(crate) created_days: i64,
}

impl CacheCleanupOptions {
    pub(crate) const fn policy(self) -> CleanupPolicy {
        CleanupPolicy {
            last_accessed_days: self.last_accessed_days,
            created_days: self.created_days,
        }
    }
}

pub(crate) struct CleanupPolicy {
    pub(crate) last_accessed_days: i64,
    pub(crate) created_days: i64,
}

pub(crate) struct ActionsCacheEntry {
    pub(crate) id: String,
    pub(crate) branch: String,
    pub(crate) key: String,
    pub(crate) size: u64,
    pub(crate) created_at: Timestamp,
    pub(crate) last_accessed_at: Option<Timestamp>,
}

pub(crate) fn run_cache_cleanup<F>(
    provider: &str,
    options: CacheCleanupOptions,
    entries: Vec<ActionsCacheEntry>,
    mut delete_entry: F,
) -> Result<()>
where
    F: FnMut(&ActionsCacheEntry) -> Result<()>,
{
    let policy = options.policy();
    let now = Timestamp::now();
    let (to_delete, to_keep) = plan_cache_cleanup(entries, &now, &policy);

    let is_ci = env::var(CI_ENV) == Ok("true".to_string());
    let dry_run = options.dry_run.unwrap_or(!is_ci);
    if options.dry_run.is_none() && !is_ci {
        println!(
            "Warning: `--dry-run` was not provided and `CI` is not `true`, so `dry-run=true` is used by default."
        );
        println!();
    }

    print_prune_plan(dry_run, &policy, &to_delete, &to_keep);

    let mut deleted_count = 0;
    let result = (|| {
        if dry_run {
            println!();
            println!("Dry run: no cache entries were deleted.");
            return Ok(());
        }

        if to_delete.is_empty() {
            println!();
            println!("No cache entries to delete.");
            return Ok(());
        }

        println!();
        println!("Deleting {} cache entries...", to_delete.len());

        for entry in &to_delete {
            delete_entry(entry)?;
            deleted_count += 1;
            println!("Deleted {}  {}  {}", entry.id, entry.branch, entry.key);
        }

        let deleted_size = total_entries_size(&to_delete);
        let kept_size = total_entries_size(&to_keep);
        let total_cache_size = deleted_size + kept_size;

        println!();
        println!(
            "Deleted {} cache entries, freed {} of {} total, kept {}.",
            to_delete.len(),
            human_size(deleted_size),
            human_size(total_cache_size),
            to_keep.len()
        );

        Ok(())
    })();

    if (options.summary || is_ci)
        && let Err(error) = append_step_summary(
            provider,
            dry_run,
            &to_delete,
            &to_keep,
            deleted_count,
            result.is_ok(),
        )
    {
        eprintln!("Warning: failed to write cache cleanup summary: {error:#}");
    }

    result
}

fn append_step_summary(
    provider: &str,
    dry_run: bool,
    to_delete: &[ActionsCacheEntry],
    to_keep: &[ActionsCacheEntry],
    deleted_count: usize,
    success: bool,
) -> Result<()> {
    let Some(path) = env::var_os("GITHUB_STEP_SUMMARY") else {
        return Ok(());
    };

    let mut summary = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .context("failed to open GITHUB_STEP_SUMMARY")?;

    let status = if success { "success" } else { "failure" };
    writeln!(summary, "\n## {provider} Actions cache cleanup\n")?;
    writeln!(summary, "- Status: {status}")?;
    writeln!(summary, "- Dry run: {dry_run}\n")?;
    writeln!(summary, "| Cache entries | Count | Size |")?;
    writeln!(summary, "| --- | ---: | ---: |")?;

    let found_count = to_delete.len() + to_keep.len();
    let planned_size = total_entries_size(to_delete);
    let found_size = planned_size + total_entries_size(to_keep);
    let deleted_size = total_entries_size(&to_delete[..deleted_count]);
    for (label, count, size) in [
        ("Found", found_count, found_size),
        ("Planned for deletion", to_delete.len(), planned_size),
        ("Deleted (freed)", deleted_count, deleted_size),
        (
            "Remaining",
            found_count - deleted_count,
            found_size - deleted_size,
        ),
    ] {
        writeln!(summary, "| {label} | {count} | {} |", human_size(size))?;
    }
    writeln!(summary)?;

    if dry_run {
        writeln!(summary, "Dry run: no cache entries were deleted.\n")?;
    } else if !success {
        writeln!(
            summary,
            "Cleanup stopped after an error. See the cleanup step logs for details.\n"
        )?;
    }

    Ok(())
}

fn print_prune_plan(
    dry_run: bool,
    policy: &CleanupPolicy,
    to_delete: &[ActionsCacheEntry],
    to_keep: &[ActionsCacheEntry],
) {
    println!("Prune plan for project");
    println!(
        "Delete cache entries with `last_accessed_at` older than {} day(s).",
        policy.last_accessed_days
    );
    println!(
        "If `last_accessed_at` is missing, delete cache entries with `created_at` older than {} day(s).",
        policy.created_days
    );
    println!(
        "If deleting would leave 0 cache entries with a real `last_accessed_at`, keep entries whose `last_accessed_at` is not `never`."
    );

    println!();
    print_entries_table("Cache entries to keep", to_keep);

    println!();
    print_entries_table(
        if dry_run {
            "Cache entries that would be deleted"
        } else {
            "Cache entries to delete"
        },
        to_delete,
    );

    let delete_size = total_entries_size(to_delete);
    let keep_size = total_entries_size(to_keep);
    let total_cache_size = delete_size + keep_size;

    println!();
    println!(
        "Summary: found {} cache entries ({} total), keep {} cache entries ({}), delete {} cache entries ({}).",
        to_keep.len() + to_delete.len(),
        human_size(total_cache_size),
        to_keep.len(),
        human_size(keep_size),
        to_delete.len(),
        human_size(delete_size)
    );
}

fn print_entries_table(title: &str, entries: &[ActionsCacheEntry]) {
    println!("{title}");

    if entries.is_empty() {
        println!("No cache entries found.");
        return;
    }

    let id_width = entries
        .iter()
        .map(|entry| entry.id.len())
        .max()
        .unwrap_or(2)
        .max("ID".len());
    let size_width = entries
        .iter()
        .map(|entry| human_size(entry.size).len())
        .max()
        .unwrap_or(4)
        .max("Size".len());
    let created_at_width = entries
        .iter()
        .map(|entry| format_timestamp(&entry.created_at))
        .map(|value| value.len())
        .max()
        .unwrap_or(10)
        .max("Created At".len());
    let branch_width = entries
        .iter()
        .map(|entry| entry.branch.len())
        .max()
        .unwrap_or(6)
        .max("Branch".len());
    let last_accessed_at_width = entries
        .iter()
        .map(|entry| format_optional_timestamp(entry.last_accessed_at.as_ref()))
        .map(|value| value.len())
        .max()
        .unwrap_or(16)
        .max("Last Accessed At".len());

    println!(
        "{:<id_width$}  {:>size_width$}  {:<created_at_width$}  {:<last_accessed_at_width$}  {:<branch_width$}  Key",
        "ID", "Size", "Created At", "Last Accessed At", "Branch",
    );

    for entry in entries {
        let created_at = format_timestamp(&entry.created_at);
        let last_accessed_at = format_optional_timestamp(entry.last_accessed_at.as_ref());
        println!(
            "{:<id_width$}  {:>size_width$}  {:<created_at_width$}  {:<last_accessed_at_width$}  {:<branch_width$}  {}",
            entry.id,
            human_size(entry.size),
            created_at,
            last_accessed_at,
            entry.branch,
            entry.key,
        );
    }
}

fn format_timestamp(timestamp: &Timestamp) -> String {
    format!("{timestamp:.0}")
}

fn format_optional_timestamp(timestamp: Option<&Timestamp>) -> String {
    timestamp.map_or_else(|| "never".to_owned(), format_timestamp)
}

fn should_delete(entry: &ActionsCacheEntry, now: &Timestamp, policy: &CleanupPolicy) -> bool {
    let (timestamp, days) = match entry.last_accessed_at {
        Some(last_accessed) => (last_accessed, policy.last_accessed_days),
        None => (entry.created_at, policy.created_days),
    };

    now.duration_since(timestamp) > SignedDuration::from_secs(days.saturating_mul(86_400))
}

fn plan_cache_cleanup(
    entries: Vec<ActionsCacheEntry>,
    now: &Timestamp,
    policy: &CleanupPolicy,
) -> (Vec<ActionsCacheEntry>, Vec<ActionsCacheEntry>) {
    let (to_delete, to_keep): (Vec<ActionsCacheEntry>, Vec<ActionsCacheEntry>) = entries
        .into_iter()
        .partition(|entry| should_delete(entry, now, policy));

    if to_keep.iter().any(|entry| entry.last_accessed_at.is_some()) {
        return (to_delete, to_keep);
    }

    let (protected_entries, to_delete): (Vec<ActionsCacheEntry>, Vec<ActionsCacheEntry>) =
        to_delete
            .into_iter()
            .partition(|entry| entry.last_accessed_at.is_some());

    let to_keep: Vec<ActionsCacheEntry> = to_keep.into_iter().chain(protected_entries).collect();

    if to_keep.is_empty() && !to_delete.is_empty() {
        println!("Skipping cache deletion because it would leave no cache entries.");
        return (Vec::new(), to_delete);
    }

    (to_delete, to_keep)
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut unit_index = 0usize;
    let mut value = bytes as f64;

    while value >= 1024.0 && unit_index + 1 < UNITS.len() {
        value /= 1024.0;
        unit_index += 1;
    }

    format!("{value:.1} {}", UNITS[unit_index])
}

fn total_entries_size(entries: &[ActionsCacheEntry]) -> u64 {
    entries.iter().map(|entry| entry.size).sum()
}
