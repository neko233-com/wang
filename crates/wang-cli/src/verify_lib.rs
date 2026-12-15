//! Read-only byte comparison. Never dispatch build-lib, run or the lifecycle.

use std::path::PathBuf;

use serde_json::{json, Value};
use wang_core::wanglib::{
    reproduce::{compare_installed_for_cli, compare_local_for_cli, CompareFailure},
    ArchiveTarget,
};

use super::inspect::query_diagnostics;

#[derive(clap::Args)]
pub(crate) struct Options {
    /// Candidate regular file (compared as data, never installed).
    archive: PathBuf,
    /// Trusted local package directory or .wang entry to check from scratch.
    #[arg(long)]
    source: PathBuf,
    /// Expected build-lib target, not inferred from the candidate.
    #[arg(long, default_value = "server")]
    target: String,
    /// Module profile used by build --mode lib (server only).
    #[arg(long)]
    profile: Option<String>,
    /// Permit already-installed, clean Git sources pinned by the declaring lock.
    #[arg(long)]
    installed_lock: bool,
    /// Emit a compact wang-verify-lib/1 document instead of the readable summary.
    #[arg(long)]
    json: bool,
}

const FORMAT: &str = "wang-verify-lib/1";

fn report(options: &Options) -> (i32, Value) {
    let compared = ArchiveTarget::parse_library_option(&options.target)
        .map_err(CompareFailure::Options)
        .and_then(|target| {
            let profile = options.profile.as_deref();
            if options.installed_lock {
                compare_installed_for_cli(&options.archive, &options.source, target, profile)
            } else {
                compare_local_for_cli(&options.archive, &options.source, target, profile)
            }
        });
    match compared {
        Ok(evidence) => {
            let same = evidence.first_difference.is_none();
            let status = if same { "match" } else { "different" };
            let doc = json!({
                "format": FORMAT, "ok": same, "status": status,
                "evidence": evidence, "error": null,
            });
            (if same { 0 } else { 1 }, doc)
        }
        Err(error) => {
            let structured = options.json.then(|| {
                (error.stage(), query_diagnostics(error.diagnostics()))
            });
            let mut doc = json!({
                "format": FORMAT, "ok": false, "status": "unverified",
                "evidence": null, "error": error.into_message(),
            });
            if let Some((stage, diagnostics)) = structured {
                doc["failure_stage"] = json!(stage);
                doc["diagnostics"] = json!(diagnostics);
            }
            (2, doc)
        }
    }
}

pub(crate) fn run(options: Options) -> i32 {
    let (code, doc) = report(&options);
    if options.json {
        println!("{doc}");
    } else if let Some(message) = doc["error"].as_str() {
        eprintln!("unverified: {}", message.trim_end());
    } else {
        let result = &doc["evidence"];
        if let Some(offset) = result["first_difference"].as_u64() {
            println!("different: first difference at byte {offset} (zero-based)");
        } else {
            println!("match: ordinary archive bytes");
        }
        for key in ["expected", "candidate"] {
            let item = &result[key];
            println!("{key}: {} bytes, sha256 {}", item["bytes"], item["sha256"].as_str().unwrap());
        }
    }
    code
}

#[cfg(test)]
mod tests;
