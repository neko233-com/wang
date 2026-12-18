use std::{io::{self, Write}, path::PathBuf};

use clap::Subcommand;
use serde_json::json;
use wang_core::editor::refactor::{
    find_usages, plan_rename, plan_rename_with_symbol, rename_patch, rename_patch_multi,
    rename_patch_with_plan, FORMAT, USAGES_FORMAT,
};
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use wang_core::editor::refactor::{export_navigation_index, navigation_hints, navigation_site};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Plan a free-function rename in one checked local file-import graph. Never writes.
    Rename {
        /// Explicit package root containing wang.toml.
        project: PathBuf,
        /// Exact slash-separated .wang path relative to the package root.
        #[arg(long)]
        file: String,
        /// Zero-based UTF-8 byte offset within the symbol token.
        #[arg(long)]
        at_byte: usize,
        /// New identifier.
        #[arg(long = "to")]
        replacement: String,
        /// Refuse if this prior checked graph's snapshot SHA-256 is stale.
        #[arg(long)]
        expect_snapshot: Option<String>,
        /// Require the exact snapshot_symbol_id from find-usages, not just the displayed name.
        #[arg(long, requires = "expect_snapshot")]
        expect_symbol: Option<String>,
    },
    /// Recheck a previewed rename and emit a text patch. One file by default; never applies it.
    RenamePatch {
        /// Explicit package root containing wang.toml.
        project: PathBuf,
        /// Exact slash-separated .wang path relative to the package root.
        #[arg(long)]
        file: String,
        /// Zero-based UTF-8 byte offset of the same selected symbol as the preview.
        #[arg(long)]
        at_byte: usize,
        /// Same new identifier as the preview.
        #[arg(long = "to")]
        replacement: String,
        /// Required checked source snapshot SHA-256 from rename preview.
        #[arg(long)]
        expect_snapshot: String,
        /// Also require the exact target and edits described by the preview's plan SHA-256.
        #[arg(long)]
        expect_plan: Option<String>,
        /// Permit multiple changed files in the same checked package and patch budget.
        #[arg(long)]
        multi_file: bool,
    },
    /// Export a bounded binary advisory index from ordinary local sources to redirected stdout.
    /// Use a quiescent, pre-materialized checkout. Never writes a file.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    IndexExport {
        /// Absolute fixed local NTFS package root, or . for the current directory.
        project: PathBuf,
    },
    /// Look up advisory declaration locations without opening any source file.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    NavHints {
        /// Absolute fixed local NTFS package root (or .) with matching manifest/lock bytes.
        project: PathBuf,
        /// Absolute path of one ordinary local index file. No pipe, device, or network path.
        #[arg(long)]
        index: PathBuf,
        /// Exact ASCII function name. Even no results do not prove absence.
        #[arg(long)]
        name: String,
    },
    /// Verify one explicit current declaration token, without resolving any usages.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    NavSite {
        /// Absolute fixed local NTFS package root, or . for the current directory.
        project: PathBuf,
        /// Explicit portable package-relative .wang path; no input packet is read.
        #[arg(long)]
        file: String,
        /// Exact inclusive UTF-8 byte start of the declaration name.
        #[arg(long)]
        start_byte: u32,
        /// Exact exclusive UTF-8 byte end of the declaration name.
        #[arg(long)]
        end_byte: u32,
        /// Exact ASCII function name.
        #[arg(long)]
        name: String,
    },
    /// Locate one checked free-function declaration and its direct calls before renaming.
    FindUsages {
        /// Explicit package root containing wang.toml.
        project: PathBuf,
        /// Exact slash-separated .wang path relative to the package root.
        #[arg(long)]
        file: String,
        /// Zero-based UTF-8 byte offset within the symbol token.
        #[arg(long)]
        at_byte: usize,
        /// Refuse if this prior checked graph's snapshot SHA-256 is stale.
        #[arg(long)]
        expect_snapshot: Option<String>,
    },
}

pub(crate) fn run(command: Command) -> i32 {
    let (value, exit) = match command {
        Command::RenamePatch { project, file, at_byte, replacement, expect_snapshot, expect_plan, multi_file } => {
            let checked = if let Some(pin) = expect_plan.as_deref() {
                rename_patch_with_plan(&project, &file, at_byte, &replacement, &expect_snapshot, pin, multi_file)
            } else if multi_file {
                rename_patch_multi(&project, &file, at_byte, &replacement, &expect_snapshot)
            } else {
                rename_patch(&project, &file, at_byte, &replacement, &expect_snapshot)
            };
            return match checked {
                Ok(patch) => {
                    let mut out = io::stdout().lock();
                    if out.write_all(&patch).and_then(|()| out.flush()).is_ok() { 0 } else {
                        eprintln!("E_REFACTOR_OUTPUT: could not write the patch");
                        1
                    }
                }
                Err(error) => {
                    eprintln!("{}: {}", error.code, error.message);
                    1
                }
            };
        }
        #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
        Command::IndexExport { project } => {
            let stdout = io::stdout();
            if std::io::IsTerminal::is_terminal(&stdout) {
                eprintln!("E_REFACTOR_INDEX_OUTPUT: redirect binary stdout");
                return 1;
            }
            let packet = match export_navigation_index(&project) {
                Ok(packet) => packet,
                Err(error) => {
                    eprintln!("{}: {}", error.code, error.message);
                    return 1;
                }
            };
            let mut out = stdout.lock();
            if out.write_all(&packet).and_then(|()| out.flush()).is_err() {
                eprintln!("E_REFACTOR_INDEX_OUTPUT: could not write the complete index");
                return 1;
            }
            return 0;
        }
        #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
        Command::NavHints { project, index, name } => {
            let hints = navigation_hints(&project, &index, &name);
            let status = if hints.is_some() { "hint" } else { "unknown" };
            (json!({
                "format": "wang-refactor-nav-hints/1",
                "status": status,
                "complete": false,
                "current": false,
                "hints": hints,
            }), 0)
        }
        #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
        Command::NavSite { project, file, start_byte, end_byte, name } => {
            let site = navigation_site(&project, &file, start_byte, end_byte, &name);
            let status = if site.is_some() { "site_present" } else { "unknown" };
            (json!({
                "format": "wang-refactor-nav-site/1",
                "status": status,
                "complete": false,
                "current": false,
                "resolved": false,
                "site": site,
            }), 0)
        }
        Command::Rename { project, file, at_byte, replacement, expect_snapshot, expect_symbol } => {
            let checked = match (expect_snapshot.as_deref(), expect_symbol.as_deref()) {
                (Some(snapshot), Some(symbol)) =>
                    plan_rename_with_symbol(&project, &file, at_byte, &replacement, snapshot, symbol),
                (snapshot, None) => plan_rename(&project, &file, at_byte, &replacement, snapshot),
                (None, Some(_)) => return 2, // rejected by clap before dispatch
            };
            match checked {
                Ok(plan) => (json!({ "format": FORMAT, "ok": true, "plan": plan, "diagnostics": [] }), 0),
                Err(error) => (json!({ "format": FORMAT, "ok": false, "plan": null, "diagnostics": [error] }), 1),
            }
        }
        Command::FindUsages { project, file, at_byte, expect_snapshot } => {
            match find_usages(&project, &file, at_byte, expect_snapshot.as_deref()) {
                Ok(report) => (json!({ "format": USAGES_FORMAT, "ok": true, "report": report, "diagnostics": [] }), 0),
                Err(error) => (json!({ "format": USAGES_FORMAT, "ok": false, "report": null, "diagnostics": [error] }), 1),
            }
        }
    };
    println!("{value}");
    exit
}
