use clap::Args;
use std::{num::NonZeroU64, path::PathBuf};
use wang_core::project_shards::pack::local::{
    prepare_local_resource_pack_with_limits, ResourcePackLimits,
};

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
    /// Reject any declared shard above this positive decimal byte budget.
    #[arg(long, value_parser = parse_shard_byte_limit)]
    max_shard_bytes: Option<NonZeroU64>,
    /// Reject total declared payload (including reused shards) above this byte budget.
    #[arg(long, value_parser = parse_pack_byte_limit)]
    max_pack_bytes: Option<NonZeroU64>,
}

pub fn run(options: Options) -> Result<(), String> {
    let prior = options.prior_sha256.as_deref();
    let packed = prepare_local_resource_pack_with_limits(
        &options.source_root, &options.store, &options.plan, prior, ResourcePackLimits {
            max_shard_bytes: options.max_shard_bytes,
            max_pack_bytes: options.max_pack_bytes,
        },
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

fn parse_shard_byte_limit(value: &str) -> Result<NonZeroU64, String> {
    parse_byte_limit(value, "max-shard-bytes")
}

fn parse_pack_byte_limit(value: &str) -> Result<NonZeroU64, String> {
    parse_byte_limit(value, "max-pack-bytes")
}

fn parse_byte_limit(value: &str, flag: &str) -> Result<NonZeroU64, String> {
    let error = || format!("{flag} must be a canonical positive decimal u64");
    if value.is_empty() || value.len() > 20 || value.starts_with('0')
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(error());
    }
    value.parse().map_err(|_| error())
}

#[cfg(test)]
mod tests {
    use super::{parse_pack_byte_limit, parse_shard_byte_limit};

    #[test]
    fn parses_only_canonical_positive_resource_shard_byte_caps() {
        assert_eq!(parse_shard_byte_limit("1").unwrap().get(), 1);
        assert_eq!(parse_shard_byte_limit("18446744073709551615").unwrap().get(), u64::MAX);
        assert_eq!(parse_pack_byte_limit("12").unwrap().get(), 12);
        assert_eq!(parse_pack_byte_limit("18446744073709551615").unwrap().get(), u64::MAX);
        for bad in ["", "0", "01", "+1", "-1", "1e2", " 1", "1 ", "18446744073709551616"] {
            assert!(parse_shard_byte_limit(bad).is_err(), "{bad:?}");
            assert_eq!(parse_pack_byte_limit(bad).unwrap_err(),
                "max-pack-bytes must be a canonical positive decimal u64", "{bad:?}");
        }
    }
}
