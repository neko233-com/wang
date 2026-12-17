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
    #[command(flatten)]
    chunk: ChunkReadOptions,
}

#[derive(Args)]
pub(super) struct ChunkReadOptions {
    /// Independently approved shard-SHA256:shard-length:index-root-SHA256, for one selected shard.
    #[arg(long, requires = "max_proof_bytes")]
    chunk_pin: Option<String>,
    /// Byte ceiling for sibling digest proofs, used only with --chunk-pin.
    #[arg(long, requires = "chunk_pin")]
    max_proof_bytes: Option<String>,
}

impl ChunkReadOptions {
    pub(super) fn explicit_pair(&self) -> Result<Option<(&str, &str)>, &'static str> {
        match (self.chunk_pin.as_deref(), self.max_proof_bytes.as_deref()) {
            (Some(pin), Some(budget)) => Ok(Some((pin, budget))),
            (None, None) => Ok(None),
            _ => Err("--chunk-pin and --max-proof-bytes must be used together"),
        }
    }
}

pub fn run(options: Options) -> Result<(), String> {
    let read_error = |error: std::io::Error| format!("E_RESOURCE_READ: {error}");
    let bytes = match options.chunk.explicit_pair().map_err(|message| format!("E_RESOURCE_READ: {message}"))? {
        Some((pin, proof_budget)) => read_local_resource_range_with_chunk_index(
            &options.store, &options.namespace, &options.receipt_sha256, &options.asset,
            &options.offset, &options.length, &options.max_verify_bytes, pin, proof_budget,
        ).map_err(read_error)?.bytes,
        None => read_local_resource_range(
            &options.store, &options.namespace, &options.receipt_sha256, &options.asset,
            &options.offset, &options.length, &options.max_verify_bytes,
        ).map_err(read_error)?.bytes,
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
        assert_eq!(ordinary.chunk.explicit_pair(), Ok(None));
        assert!(parse(&["--chunk-pin", "pin"]).is_err());
        assert!(parse(&["--max-proof-bytes", "0"]).is_err());
        let opted_in = parse(&["--chunk-pin", "pin", "--max-proof-bytes", "0"]).unwrap().options;
        assert_eq!(opted_in.chunk.explicit_pair(), Ok(Some(("pin", "0"))));
    }
}
