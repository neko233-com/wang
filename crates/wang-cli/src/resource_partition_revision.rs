use clap::Args;
use std::{io::Write, path::PathBuf};
use wang_core::project_shards::pack::local::publish_local_resource_partition_revision_from_file;

#[derive(Args)]
pub struct Options {
    /// Dedicated absolute local directory containing the candidate.
    #[arg(long)]
    source_root: PathBuf,
    /// One ordinary direct filename beneath --source-root.
    #[arg(long)]
    candidate: String,
    /// Disjoint canonical store with a writer lock, shards and catalog.
    #[arg(long)]
    store: PathBuf,
    /// Explicit expected stable resource namespace.
    #[arg(long)]
    namespace: String,
    /// Independent lowercase SHA-256 pin of the installed parent index.
    #[arg(long, value_parser = parse_parent_pin)]
    parent_sha256: [u8; 32],
    /// Independent lowercase SHA-256 pin of the supplied candidate file.
    #[arg(long, value_parser = parse_candidate_pin)]
    candidate_sha256: [u8; 32],
    /// Stable partition ID, exactly 32 lowercase hexadecimal digits.
    #[arg(long, value_parser = parse_partition_id)]
    partition_id: [u8; 16],
}

pub(super) fn parse_hex<const N: usize>(value: &str, label: &str) -> Result<[u8; N], String> {
    let error = || format!("{label} requires exactly {} lowercase hexadecimal digits", 2 * N);
    if value.len() != 2 * N || !value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(error());
    }
    let mut out = [0; N];
    for (offset, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[2 * offset..2 * offset + 2], 16).map_err(|_| error())?;
    }
    Ok(out)
}

pub(super) fn parse_parent_pin(value: &str) -> Result<[u8; 32], String> {
    parse_hex(value, "parent-sha256")
}

fn parse_candidate_pin(value: &str) -> Result<[u8; 32], String> {
    parse_hex(value, "candidate-sha256")
}

pub(super) fn parse_partition_id(value: &str) -> Result<[u8; 16], String> {
    parse_hex(value, "partition-id")
}

fn lower_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn run(options: Options) -> Result<(), String> {
    let published = publish_local_resource_partition_revision_from_file(
        &options.source_root, &options.store, &options.candidate, &options.namespace,
        options.parent_sha256, options.partition_id, options.candidate_sha256,
    ).map_err(|error| format!("E_RESOURCE_PARTITION_REVISION: {error}"))?;
    let result = serde_json::json!({
        "schema": "wang.resource-partition-revision.result/1",
        "namespace": published.index.index().namespace(),
        "parent_sha256": lower_hex(&options.parent_sha256),
        "partition_id": lower_hex(&options.partition_id),
        "index_key": published.key,
        "index_sha256": lower_hex(&published.index.sha256()),
        "index_bytes": published.index.bytes().len().to_string(),
        "newly_published_index_bytes": published.newly_published_index_bytes.to_string(),
    });
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{result}").and_then(|()| stdout.flush())
        .map_err(|error| format!("E_RESOURCE_PARTITION_REVISION: {error}"))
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
    fn partition_revision_arguments_bind_two_exact_pins_and_one_partition_without_io() {
        let fixed = ["wang", "--source-root", r"X:\not-opened-source", "--store",
            r"X:\not-opened-store", "--namespace", "studio.game", "--candidate", "next.parts"];
        let parse = |parent: &str, candidate: &str, partition: &str| {
            let pins = ["--parent-sha256", parent, "--candidate-sha256", candidate,
                "--partition-id", partition];
            Arguments::try_parse_from(fixed.into_iter().map(str::to_owned)
                .chain(pins.into_iter().map(str::to_owned)))
        };
        let parent = "ab".repeat(32);
        let candidate = "cd".repeat(32);
        let partition = "ef".repeat(16);
        let parsed = parse(&parent, &candidate, &partition).unwrap().options;
        assert_eq!(parsed.parent_sha256, [0xab; 32]);
        assert_eq!(parsed.candidate_sha256, [0xcd; 32]);
        assert_eq!(parsed.partition_id, [0xef; 16]);
        assert_eq!(parsed.candidate, "next.parts");
        assert!(parse(&parent.to_uppercase(), &candidate, &partition).is_err());
        assert!(parse(&parent, &candidate[..63], &partition).is_err());
        assert!(parse(&parent, &candidate, &partition[..31]).is_err());
        assert!(Arguments::try_parse_from(fixed).is_err());
    }
}
