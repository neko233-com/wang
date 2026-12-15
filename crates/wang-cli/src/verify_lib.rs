//! Read-only byte comparison. Never dispatch build-lib, run or the lifecycle.

use std::path::PathBuf;

use serde_json::{json, Value};
use wang_core::wanglib::{reproduce::compare_local, ArchiveTarget};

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
    /// Emit a compact wang-verify-lib/1 document instead of the readable summary.
    #[arg(long)]
    json: bool,
}

const FORMAT: &str = "wang-verify-lib/1";

fn report(options: &Options) -> (i32, Value) {
    let compared = ArchiveTarget::parse_library_option(&options.target).and_then(|target| {
        compare_local(
            &options.archive,
            &options.source,
            target,
            options.profile.as_deref(),
        )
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
        Err(error) => (2, json!({
            "format": FORMAT, "ok": false, "status": "unverified",
            "evidence": null, "error": error,
        })),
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
