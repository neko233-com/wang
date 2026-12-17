use std::path::PathBuf;

use clap::Subcommand;
use serde_json::json;
use wang_core::editor::refactor::{plan_rename, FORMAT};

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
    },
}

pub(crate) fn run(command: Command) -> i32 {
    let Command::Rename { project, file, at_byte, replacement, expect_snapshot } = command;
    let (value, exit) = match plan_rename(&project, &file, at_byte, &replacement, expect_snapshot.as_deref()) {
        Ok(plan) => (json!({ "format": FORMAT, "ok": true, "plan": plan, "diagnostics": [] }), 0),
        Err(error) => (json!({ "format": FORMAT, "ok": false, "plan": null, "diagnostics": [error] }), 1),
    };
    println!("{value}");
    exit
}
