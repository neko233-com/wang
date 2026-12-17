use clap::Args;
use std::{fmt::Write as _, io::Write as _, path::PathBuf};
use wang_core::project_shards::pack::local::{
    prepare_local_striped_asset_from_plan, read_local_striped_asset_range, LocalStripedAssetInstall,
};

#[derive(Args)]
pub struct PackOptions {
    /// Exact absolute local source directory, disjoint from the store.
    #[arg(long)]
    source_root: PathBuf,
    /// Plain direct source file name within --source-root.
    #[arg(long)]
    source_leaf: String,
    /// Exact absolute, already provisioned local resource store.
    #[arg(long)]
    store: PathBuf,
    /// Stable namespace of this one ordinary striped asset.
    #[arg(long)]
    namespace: String,
    /// Exact lowercase 16-byte asset ID.
    #[arg(long)]
    asset: String,
    /// Ordered SHA256:LENGTH, repeated for 2–16 nonempty stripes. Lengths are canonical decimal.
    #[arg(long = "stripe", required = true, value_name = "SHA256:LENGTH")]
    stripes: Vec<String>,
    /// Independently retained exact striped receipt SHA-256 for explicit same-ordinal reuse.
    #[arg(long)]
    prior_receipt_sha256: Option<String>,
    /// Maximum complete source asset bytes, canonical decimal u64.
    #[arg(long)]
    max_source_bytes: String,
    /// Maximum logical size of a live stage, canonical decimal u64.
    #[arg(long)]
    max_stage_bytes: String,
    /// Maximum possible new payload, index and receipt bytes before reuse, canonical decimal u64.
    #[arg(long)]
    max_publication_bytes: String,
}

#[derive(Args)]
pub struct ReadOptions {
    /// Exact absolute local resource store.
    #[arg(long)]
    store: PathBuf,
    /// Exact namespace of the independently pinned striped receipt.
    #[arg(long)]
    namespace: String,
    /// Independently approved lowercase SHA-256 of the striped receipt.
    #[arg(long)]
    receipt_sha256: String,
    /// Exact lowercase 16-byte asset ID.
    #[arg(long)]
    asset: String,
    /// Relative byte offset within the asset, canonical decimal u64.
    #[arg(long)]
    offset: String,
    /// Nonempty output length up to 1 MiB, canonical decimal u64.
    #[arg(long)]
    length: String,
    /// Aggregate touched payload chunk byte ceiling, canonical decimal u64.
    #[arg(long)]
    max_verify_bytes: String,
    /// Separate aggregate sibling proof byte ceiling, canonical decimal u64.
    #[arg(long)]
    max_proof_bytes: String,
}

fn hex(bytes: [u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in bytes { write!(&mut out, "{byte:02x}").unwrap(); }
    out
}

fn receipt_value(installed: LocalStripedAssetInstall) -> serde_json::Value {
    serde_json::json!({
        "schema": "wang.resource-striped-pack.result/1",
        "exported_receipt_sha256": hex(installed.receipt_sha256),
        "receipt_key": installed.receipt_key,
        "receipt_bytes": installed.receipt_bytes.to_string(),
        "newly_published_receipt_bytes": installed.new_receipt_bytes.to_string(),
        "reused_stripes": installed.reused_stripes,
        "newly_published_shard_bytes": installed.new_shard_bytes.to_string(),
        "newly_published_sidecar_bytes": installed.new_sidecar_bytes.to_string(),
        "logical_peak_stage_bytes": installed.peak_owned_stage_bytes.to_string(),
    })
}

pub fn run_pack(options: PackOptions) -> Result<(), String> {
    let error = |why: std::io::Error| format!("E_RESOURCE_STRIPED_PACK: {why}");
    let installed = prepare_local_striped_asset_from_plan(
        &options.source_root, &options.source_leaf, &options.store, &options.namespace, &options.asset,
        &options.stripes, options.prior_receipt_sha256.as_deref(),
        &options.max_source_bytes, &options.max_stage_bytes, &options.max_publication_bytes,
    ).map_err(error)?;
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", receipt_value(installed)).and_then(|()| stdout.flush()).map_err(error)
}

pub fn run_read(options: ReadOptions) -> Result<(), String> {
    let error = |why: std::io::Error| format!("E_RESOURCE_STRIPED_READ: {why}");
    let verified = read_local_striped_asset_range(
        &options.store, &options.namespace, &options.receipt_sha256, &options.asset,
        &options.offset, &options.length, &options.max_verify_bytes, &options.max_proof_bytes,
    ).map_err(error)?;
    // No stdout call is made until every touched stripe has verified.
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&verified.bytes).and_then(|()| stdout.flush()).map_err(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cli, Command};
    use clap::Parser;

    #[test]
    fn striped_cli_requires_its_exact_opt_in_and_preserves_order() {
        let pack = [
            "wang", "resource-striped-pack", "--source-root", r"X:\unused-source", "--source-leaf", "one.bin",
            "--store", r"X:\unused-store", "--namespace", "studio.game", "--asset", "asset",
            "--max-source-bytes", "7", "--max-stage-bytes", "512", "--max-publication-bytes", "1024",
        ];
        let parse = |tail: &[&str]| Cli::try_parse_from(pack.into_iter().chain(tail.iter().copied()));
        assert!(parse(&[]).is_err());
        let cli = parse(&["--stripe", "first:4", "--stripe", "second:3"]).unwrap();
        let Command::ResourceStripedPack(options) = cli.command else { panic!("wrong subcommand") };
        assert_eq!(options.stripes, vec![String::from("first:4"), String::from("second:3")]);
        let read = [
            "wang", "resource-striped-read", "--store", r"X:\unused-store",
            "--namespace", "studio.game", "--asset", "asset", "--receipt-sha256", "pin",
            "--offset", "2", "--length", "3", "--max-verify-bytes", "6",
        ];
        assert!(Cli::try_parse_from(read).is_err());
        assert!(matches!(Cli::try_parse_from(read.into_iter().chain(["--max-proof-bytes", "0"])).unwrap().command,
            Command::ResourceStripedRead(_)));
    }

    #[test]
    fn striped_cli_exports_a_candidate_pin_and_exact_decimal_sizes() {
        let row = receipt_value(LocalStripedAssetInstall {
            receipt_sha256: [0x11; 32], receipt_key: "catalog/test.stripes".into(), receipt_bytes: 330,
            new_receipt_bytes: 330, reused_stripes: 1, new_shard_bytes: (1u64 << 53) + 1,
            new_sidecar_bytes: 136, peak_owned_stage_bytes: (1u64 << 53) + 1,
        });
        assert_eq!(row["schema"], "wang.resource-striped-pack.result/1");
        let pin = "11".repeat(32);
        assert_eq!(row["exported_receipt_sha256"].as_str(), Some(pin.as_str()));
        assert_eq!(row["newly_published_shard_bytes"], "9007199254740993");
        assert_eq!(row["reused_stripes"], 1);
    }
}
