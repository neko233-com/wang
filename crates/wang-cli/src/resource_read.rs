use clap::Args;
use std::{io::Write, path::PathBuf};
use wang_core::project_shards::pack::local::{read_local_resource_range, read_local_resource_range_with_chunk_index};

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
    /// Output length in bytes, up to 1 MiB (nonempty with --chunk-pin).
    #[arg(long)]
    length: String,
    /// Verification budget: whole shard by default, touched payload chunks with --chunk-pin.
    #[arg(long)]
    max_verify_bytes: String,
    /// Independently approved shard-SHA256:shard-length:index-root-SHA256, for one selected shard.
    #[arg(long, requires = "max_proof_bytes")]
    chunk_pin: Option<String>,
    /// Byte ceiling for sibling digest proofs, used only with --chunk-pin.
    #[arg(long, requires = "chunk_pin")]
    max_proof_bytes: Option<String>,
}

pub fn run(options: Options) -> Result<(), String> {
    let read_error = |error: std::io::Error| format!("E_RESOURCE_READ: {error}");
    let bytes = match (&options.chunk_pin, &options.max_proof_bytes) {
        (Some(pin), Some(proof_budget)) => read_local_resource_range_with_chunk_index(
            &options.store, &options.namespace, &options.receipt_sha256, &options.asset,
            &options.offset, &options.length, &options.max_verify_bytes, pin, proof_budget,
        ).map_err(read_error)?.bytes,
        (None, None) => read_local_resource_range(
            &options.store, &options.namespace, &options.receipt_sha256, &options.asset,
            &options.offset, &options.length, &options.max_verify_bytes,
        ).map_err(read_error)?.bytes,
        _ => return Err("E_RESOURCE_READ: --chunk-pin and --max-proof-bytes must be used together".into()),
    };
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&bytes).and_then(|()| stdout.flush()).map_err(read_error)
}

#[cfg(test)]
mod tests {
    use super::Options;
    use clap::Parser;

    #[derive(Parser)]
    struct Arguments {
        #[command(flatten)]
        options: Options,
    }

    #[test]
    fn chunk_read_requires_pin_and_proof_budget_as_an_explicit_pair() {
        let fixed = [
            "wang", "--store", r"X:\not-opened-store", "--namespace", "studio.game",
            "--receipt-sha256", "receipt", "--asset", "asset", "--offset", "0",
            "--length", "3", "--max-verify-bytes", "6",
        ];
        let parse = |tail: &[&str]| Arguments::try_parse_from(fixed.into_iter().chain(tail.iter().copied()));
        let ordinary = parse(&[]).unwrap().options;
        assert!(ordinary.chunk_pin.is_none() && ordinary.max_proof_bytes.is_none());
        assert!(parse(&["--chunk-pin", "pin"]).is_err());
        assert!(parse(&["--max-proof-bytes", "0"]).is_err());
        let opted_in = parse(&["--chunk-pin", "pin", "--max-proof-bytes", "0"]).unwrap().options;
        assert_eq!(opted_in.chunk_pin.as_deref(), Some("pin"));
        assert_eq!(opted_in.max_proof_bytes.as_deref(), Some("0"));
    }
}
