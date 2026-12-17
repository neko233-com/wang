use clap::Args;
use std::{fmt::Write as _, io::Write as _, path::PathBuf};
use wang_core::project_shards::pack::local::{install_local_resource_chunk_index, LocalChunkIndexInstall};

#[derive(Args)]
pub struct Options {
    /// Exact local resource store.
    #[arg(long)]
    store: PathBuf,
    /// Stable namespace of the explicitly pinned V2 receipt.
    #[arg(long)]
    namespace: String,
    /// Independently retained lowercase SHA-256 of the V2 receipt.
    #[arg(long)]
    receipt_sha256: String,
    /// Independently expected lowercase SHA-256 of one receipt-listed shard.
    #[arg(long)]
    shard_sha256: String,
    /// Expected exact shard length, canonical decimal u64.
    #[arg(long)]
    shard_length: String,
    /// Ceiling for the selected shard's complete read, canonical decimal u64.
    #[arg(long)]
    max_shard_bytes: String,
    /// Ceiling for the final index and logical stage, canonical decimal u64.
    #[arg(long)]
    max_index_bytes: String,
}

fn hex(bytes: [u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in bytes { write!(&mut out, "{byte:02x}").unwrap(); }
    out
}

fn receipt_value(installed: LocalChunkIndexInstall) -> serde_json::Value {
    let shard_sha256 = hex(installed.pin.shard.digest);
    let shard_length = installed.pin.shard.len.to_string();
    let index_root_sha256 = hex(installed.pin.root);
    let chunk_pin = format!("{shard_sha256}:{shard_length}:{index_root_sha256}");
    serde_json::json!({
        "schema": "wang.resource-chunk-index.result/1",
        "exported_chunk_pin": chunk_pin,
        "shard_sha256": shard_sha256,
        "shard_length": shard_length,
        "index_root_sha256": index_root_sha256,
        "index_key": installed.key,
        "index_sha256": hex(installed.sha256),
        "index_bytes": installed.stored_bytes.to_string(),
        "newly_published_index_bytes": installed.newly_added_bytes.to_string(),
        "logical_peak_stage_bytes": installed.peak_owned_stage_bytes.to_string(),
    })
}

pub fn run(options: Options) -> Result<(), String> {
    let error = |why: std::io::Error| format!("E_RESOURCE_CHUNK_INDEX: {why}");
    let installed = install_local_resource_chunk_index(
        &options.store, &options.namespace, &options.receipt_sha256,
        &options.shard_sha256, &options.shard_length, &options.max_shard_bytes,
        &options.max_index_bytes,
    ).map_err(error)?;
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", receipt_value(installed)).and_then(|()| stdout.flush()).map_err(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wang_core::project_shards::pack::{chunks::ChunkIndexPin, ShardObject};

    #[test]
    fn chunk_index_receipt_exports_pin_separately_from_file_digest() {
        let row = receipt_value(LocalChunkIndexInstall {
            pin: ChunkIndexPin { shard: ShardObject { digest: [0x11; 32], len: (1u64 << 53) + 1 },
                root: [0x22; 32] },
            key: "catalog/test.chunks".into(), sha256: [0x33; 32], stored_bytes: 4294967297,
            newly_added_bytes: 0, peak_owned_stage_bytes: 4294967297,
        });
        assert_eq!(row["schema"], "wang.resource-chunk-index.result/1");
        let pin = format!("{}:9007199254740993:{}", "11".repeat(32), "22".repeat(32));
        assert_eq!(row["exported_chunk_pin"].as_str(), Some(pin.as_str()));
        let file_digest = "33".repeat(32);
        assert_eq!(row["index_sha256"].as_str(), Some(file_digest.as_str()));
        assert_eq!(row["index_bytes"], "4294967297");
        assert_eq!(row["newly_published_index_bytes"], "0");
    }
}
