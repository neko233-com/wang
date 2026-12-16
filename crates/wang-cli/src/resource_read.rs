use clap::Args;
use std::{io::Write, path::PathBuf};
use wang_core::project_shards::pack::local::read_local_resource_range;

#[derive(Args)]
pub struct Options {
    /// Exact absolute local resource store.
    #[arg(long)]
    store: PathBuf,
    /// Stable namespace in the explicitly pinned receipt.
    #[arg(long)]
    namespace: String,
    /// Independently retained lowercase V2 receipt SHA-256.
    #[arg(long)]
    receipt_sha256: String,
    /// Exact lowercase 16-byte asset ID.
    #[arg(long)]
    asset: String,
    /// Byte offset within the asset, canonical u64 decimal.
    #[arg(long)]
    offset: String,
    /// Output length in bytes, up to 1 MiB.
    #[arg(long)]
    length: String,
    /// Explicit budget for whole-shard verification I/O, in bytes.
    #[arg(long)]
    max_verify_bytes: String,
}

pub fn run(options: Options) -> Result<(), String> {
    let result = read_local_resource_range(&options.store, &options.namespace, &options.receipt_sha256,
        &options.asset, &options.offset, &options.length, &options.max_verify_bytes)
        .map_err(|error| format!("E_RESOURCE_READ: {error}"))?;
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&result.bytes).and_then(|()| stdout.flush())
        .map_err(|error| format!("E_RESOURCE_READ: {error}"))
}
