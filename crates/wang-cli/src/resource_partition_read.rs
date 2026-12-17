use clap::Args;
use super::resource_read::ChunkReadOptions;
use std::{io::{Read, Write}, path::PathBuf};
use wang_core::project_shards::pack::local::{
    open_local_resource_partition_revision_range, read_local_resource_partition_checkpoint_range,
    read_local_resource_partition_range, read_local_resource_partition_range_with_chunk_index,
    LocalChunkPartitionReadPin,
};

#[derive(Args)]
pub struct Options {
    /// Exact absolute local resource store.
    #[arg(long)]
    store: PathBuf,
    /// Stable namespace in the explicitly pinned partition index.
    #[arg(long)]
    namespace: String,
    /// Independently retained lowercase .parts index SHA-256.
    #[arg(long, required_unless_present = "selection_sha256")]
    index_sha256: Option<String>,
    /// Independently retained lowercase SHA-256 of an already persisted selection receipt.
    #[arg(long, conflicts_with_all = ["index_sha256", "next_index_sha256", "revision_partition"])]
    selection_sha256: Option<String>,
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
    /// Optional next .parts pin, witnessed by this exact read. Never persisted.
    #[arg(long, requires_all = ["index_sha256", "revision_partition"], conflicts_with = "chunk_pin")]
    next_index_sha256: Option<String>,
    /// Stable partition ID whose receipt changed; required with the next pin.
    #[arg(long, requires = "next_index_sha256", conflicts_with = "chunk_pin")]
    revision_partition: Option<String>,
    #[command(flatten)]
    chunk: ChunkReadOptions,
}

pub fn run(options: Options) -> Result<(), String> {
    let read_error = |error: std::io::Error| format!("E_RESOURCE_PARTITION_READ: {error}");
    let bytes = if let Some((pin, proof_budget)) = options.chunk.explicit_pair()
        .map_err(|message| format!("E_RESOURCE_PARTITION_READ: {message}"))?
    {
        let source = match (
            &options.index_sha256, &options.selection_sha256,
            &options.next_index_sha256, &options.revision_partition,
        ) {
            (Some(index), None, None, None) => LocalChunkPartitionReadPin::Index(index),
            (None, Some(selection), None, None) => LocalChunkPartitionReadPin::Checkpoint(selection),
            _ => return Err("E_RESOURCE_PARTITION_READ: chunk mode requires one index or checkpoint and no revision".into()),
        };
        read_local_resource_partition_range_with_chunk_index(
            &options.store, &options.namespace, source, &options.asset, &options.offset,
            &options.length, &options.max_verify_bytes, pin, proof_budget,
        ).map_err(read_error)?.bytes
    } else {
        match (
            &options.index_sha256, &options.selection_sha256,
            &options.next_index_sha256, &options.revision_partition,
        ) {
            (Some(parent), None, Some(next), Some(partition)) => {
                let mut stream = open_local_resource_partition_revision_range(
                    &options.store, &options.namespace, parent, next, partition,
                    &options.asset, &options.offset, &options.length, &options.max_verify_bytes,
                ).map_err(read_error)?;
                // Preserve the normal bounded all-source-bytes-before-stdout contract.
                // The Core adapter caps the exact range at 1 MiB before store access.
                let mut bytes = vec![0; stream.remaining() as usize];
                stream.read_exact(&mut bytes).map_err(read_error)?;
                bytes
            }
            (Some(index), None, None, None) => read_local_resource_partition_range(
                &options.store, &options.namespace, index, &options.asset,
                &options.offset, &options.length, &options.max_verify_bytes,
            ).map_err(read_error)?.bytes,
            (None, Some(selection), None, None) => read_local_resource_partition_checkpoint_range(
                &options.store, &options.namespace, selection, &options.asset,
                &options.offset, &options.length, &options.max_verify_bytes,
            ).map_err(read_error)?.bytes,
            _ => return Err("E_RESOURCE_PARTITION_READ: choose an index with an optional revision pair, or a selection receipt alone".into()),
        }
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
    fn persisted_selection_pin_replaces_index_and_cannot_request_a_revision() {
        let fixed = [
            "wang", "--store", r"X:\not-opened-store", "--namespace", "studio.game",
            "--asset", "asset", "--offset", "4", "--length", "2", "--max-verify-bytes", "6",
        ];
        let parse = |tail: &[&str]| Arguments::try_parse_from(fixed.into_iter().chain(tail.iter().copied()));
        let opted_in = parse(&["--selection-sha256", "receipt"]).unwrap().options;
        assert_eq!(opted_in.selection_sha256.as_deref(), Some("receipt"));
        assert!(opted_in.index_sha256.is_none());
        assert!(parse(&[]).is_err());
        for incompatible in [
            vec!["--selection-sha256", "receipt", "--index-sha256", "index"],
            vec!["--selection-sha256", "receipt", "--next-index-sha256", "next", "--revision-partition", "id"],
            vec!["--selection-sha256", "receipt", "--revision-partition", "id"],
        ] {
            assert!(parse(&incompatible).is_err(), "{incompatible:?}");
        }
    }

    #[test]
    fn optional_revision_read_requires_both_flags_without_opening_the_store() {
        let fixed = [
            "wang", "--store", r"X:\not-opened-store", "--namespace", "studio.game",
            "--index-sha256", "parent", "--asset", "asset",
            "--offset", "4", "--length", "2", "--max-verify-bytes", "6",
        ];
        let next = "ab".repeat(32);
        let partition = "cd".repeat(16);
        let parse = |tail: &[&str]| {
            Arguments::try_parse_from(fixed.into_iter().chain(tail.iter().copied()))
        };
        let ordinary = parse(&[]).unwrap().options;
        assert!(ordinary.next_index_sha256.is_none());
        assert!(ordinary.revision_partition.is_none());
        for flags in [
            ["--next-index-sha256", next.as_str()],
            ["--revision-partition", partition.as_str()],
        ] {
            assert_eq!(parse(&flags).err().unwrap().kind(), clap::error::ErrorKind::MissingRequiredArgument);
        }
        let revision = parse(&["--next-index-sha256", &next, "--revision-partition", &partition])
            .unwrap().options;
        assert_eq!(revision.next_index_sha256.as_deref(), Some(next.as_str()));
        assert_eq!(revision.revision_partition.as_deref(), Some(partition.as_str()));
    }

    #[test]
    fn partition_chunk_pair_is_explicit_for_either_pin_and_conflicts_with_revision() {
        let fixed = [
            "wang", "--store", r"X:\not-opened-store", "--namespace", "studio.game",
            "--asset", "asset", "--offset", "4", "--length", "2", "--max-verify-bytes", "6",
        ];
        let parse = |tail: &[&str]| Arguments::try_parse_from(fixed.into_iter().chain(tail.iter().copied()));
        for mode in ["--index-sha256", "--selection-sha256"] {
            assert!(parse(&[mode, "scope", "--chunk-pin", "pin"]).is_err());
            assert!(parse(&[mode, "scope", "--max-proof-bytes", "32"]).is_err());
            let picked = parse(&[mode, "scope", "--chunk-pin", "pin", "--max-proof-bytes", "32"]).unwrap();
            assert_eq!(picked.options.chunk.explicit_pair().unwrap(), Some(("pin", "32")));
        }
        assert!(parse(&["--index-sha256", "parent", "--next-index-sha256", "next", "--revision-partition", "id",
            "--chunk-pin", "pin", "--max-proof-bytes", "32"]).is_err());
    }
}
