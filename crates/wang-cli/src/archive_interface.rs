//! Explicit check-only query. No project discovery, install, hooks or runtime.
use std::path::PathBuf;

use serde_json::json;

#[derive(clap::Args)]
pub(crate) struct Options {
    /// One ordinary server ABI2 .wanglib (maximum 1 MiB).
    archive: PathBuf,
    /// Compact wang-archive-interface/1 JSON instead of pretty JSON.
    #[arg(long)]
    json: bool,
}

pub(crate) fn run(options: Options) -> i32 {
    let format = "wang-archive-interface/1";
    let (code, doc) = match wang_core::wanglib::inspection::inspect(&options.archive) {
        Ok(interface) => (0, json!({"format":format,"ok":true,"interface":interface,"error":null})),
        Err(error) => (1, json!({"format":format,"ok":false,"interface":null,"error":error})),
    };
    if options.json {
        println!("{doc}");
    } else {
        println!("{doc:#}");
    }
    code
}
