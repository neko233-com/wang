use clap::Args;
use std::{io::{Read, Write}, path::PathBuf};
use wang_core::project_shards::pack::local::{
    open_local_resource_partition_revision_range, read_local_resource_partition_range,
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
    #[arg(long)]
    index_sha256: String,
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
    /// Optional next .parts pin, witnessed by this exact read. Never persisted.
    #[arg(long, requires = "revision_partition")]
    next_index_sha256: Option<String>,
    /// Stable partition ID whose receipt changed; required with the next pin.
    #[arg(long, requires = "next_index_sha256")]
    revision_partition: Option<String>,
}

pub fn run(options: Options) -> Result<(), String> {
    match (&options.next_index_sha256, &options.revision_partition) {
        (Some(next), Some(partition)) => {
            let mut stream = open_local_resource_partition_revision_range(
                &options.store, &options.namespace, &options.index_sha256, next, partition,
                &options.asset, &options.offset, &options.length, &options.max_verify_bytes,
            ).map_err(|error| format!("E_RESOURCE_PARTITION_READ: {error}"))?;
            // Preserve the normal bounded all-source-bytes-before-stdout contract.
            // The Core adapter caps the exact range at 1 MiB before store access.
            let mut bytes = vec![0; stream.remaining() as usize];
            stream.read_exact(&mut bytes)
                .map_err(|error| format!("E_RESOURCE_PARTITION_READ: {error}"))?;
            let mut stdout = std::io::stdout().lock();
            return stdout.write_all(&bytes).and_then(|()| stdout.flush())
                .map_err(|error| format!("E_RESOURCE_PARTITION_READ: {error}"));
        }
        (None, None) => {}
        _ => return Err("E_RESOURCE_PARTITION_READ: a next index pin and revision partition are both required".into()),
    }
    let result = read_local_resource_partition_range(&options.store, &options.namespace, &options.index_sha256,
        &options.asset, &options.offset, &options.length, &options.max_verify_bytes)
        .map_err(|error| format!("E_RESOURCE_PARTITION_READ: {error}"))?;
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&result.bytes).and_then(|()| stdout.flush())
        .map_err(|error| format!("E_RESOURCE_PARTITION_READ: {error}"))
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
}
