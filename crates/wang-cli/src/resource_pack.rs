use clap::Args;
use std::path::PathBuf;
use wang_core::project_shards::pack::local::prepare_local_resource_pack;

#[derive(Args)]
pub struct Options {
    /// Exact absolute local source directory containing the plan and assets.
    #[arg(long)]
    source_root: PathBuf,
    /// Disjoint canonical store with writer.lock, shards/ and catalog/.
    #[arg(long)]
    store: PathBuf,
    /// One plain TOML filename directly under --source-root.
    #[arg(long)]
    plan: String,
    /// Explicit lowercase SHA-256 of a retained V2 receipt. Never inferred.
    #[arg(long)]
    prior_sha256: Option<String>,
}

pub fn run(options: Options) -> Result<(), String> {
    let packed = prepare_local_resource_pack(
        &options.source_root, &options.store, &options.plan, options.prior_sha256.as_deref(),
    ).map_err(|error| format!("E_RESOURCE_PACK: {error}"))?;
    let hex = |digest: [u8; 32]| digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let snapshot = packed.snapshot;
    let reuse = packed.reuse;
    // Decimal strings preserve byte counts in consumers with 53-bit numbers.
    println!("{}", serde_json::json!({
        "schema": "wang.resource-pack.result/1",
        "namespace": snapshot.descriptor.namespace(),
        "catalog_sha256": hex(snapshot.descriptor.root().digest()),
        "manifest_key": snapshot.manifest_key,
        "manifest_sha256": hex(snapshot.manifest_sha256),
        "reuse_receipt_key": reuse.key,
        "reuse_receipt_sha256": hex(reuse.sha256),
        "changed_shards": snapshot.pack.changed_shards,
        "retained_shards": snapshot.disk.verified_retained_shards,
        "retained_shard_bytes_verified": snapshot.disk.verified_retained_shard_bytes.to_string(),
        "changed_shard_bytes": snapshot.disk.newly_published_shard_bytes.to_string(),
        "changed_catalog_bytes": snapshot.disk.newly_published_metadata_bytes.to_string(),
        "changed_receipt_bytes": reuse.disk.newly_published_metadata_bytes.to_string(),
        "logical_peak_stage_bytes": snapshot.disk.peak_owned_stage_bytes.max(reuse.disk.peak_owned_stage_bytes).to_string(),
    }));
    Ok(())
}