use super::resource_partition_revision::{parse_hex, parse_parent_pin, parse_partition_id};
use clap::Args;
use std::{io::{IsTerminal, Write}, path::PathBuf};
use wang_core::project_shards::pack::local::prepare_local_resource_partition_candidate;

#[derive(Args)]
pub struct Options {
    /// Canonical absolute local store containing the parent and selected receipts.
    #[arg(long)]
    store: PathBuf,
    /// Expected stable resource namespace.
    #[arg(long)]
    namespace: String,
    /// Independent lowercase SHA-256 pin of the installed parent index.
    #[arg(long, value_parser = parse_parent_pin)]
    parent_sha256: [u8; 32],
    /// Stable partition ID, exactly 32 lowercase hexadecimal digits.
    #[arg(long, value_parser = parse_partition_id)]
    partition_id: [u8; 16],
    /// Independent lowercase SHA-256 pin of the existing child V2 receipt.
    #[arg(long, value_parser = parse_child_receipt_pin)]
    child_receipt_sha256: [u8; 32],
}

fn parse_child_receipt_pin(value: &str) -> Result<[u8; 32], String> {
    parse_hex(value, "child-receipt-sha256")
}

pub fn run(options: Options) -> Result<(), String> {
    let stdout = std::io::stdout();
    if stdout.is_terminal() {
        return Err("E_RESOURCE_PARTITION_CANDIDATE: use a binary-safe stdout pipe or redirection".into());
    }
    let encoded = prepare_local_resource_partition_candidate(
        &options.store, &options.namespace, options.parent_sha256,
        options.partition_id, options.child_receipt_sha256,
    ).map_err(|error| format!("E_RESOURCE_PARTITION_CANDIDATE: {error}"))?;
    // No bytes are emitted until source validation and encoding finish.
    // A transport error is not transactional; callers must discard partial output.
    let mut stdout = stdout.lock();
    stdout.write_all(encoded.bytes()).and_then(|()| stdout.flush())
        .map_err(|error| format!("E_RESOURCE_PARTITION_CANDIDATE: {error}"))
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
    fn partition_candidate_requires_explicit_parent_partition_and_receipt_without_io() {
        let parent = "a7".repeat(32);
        let partition = "b8".repeat(16);
        let receipt = "c9".repeat(32);
        let fixed = ["wang", "--store", r"X:\not-opened-store", "--namespace", "studio.game",
            "--parent-sha256", &parent, "--partition-id", &partition];
        let parse = |value: &str| {
            Arguments::try_parse_from(fixed.into_iter().map(str::to_owned)
                .chain(["--child-receipt-sha256", value].into_iter().map(str::to_owned)))
        };
        let parsed = parse(&receipt).unwrap().options;
        assert_eq!(parsed.parent_sha256, [0xa7; 32]);
        assert_eq!(parsed.partition_id, [0xb8; 16]);
        assert_eq!(parsed.child_receipt_sha256, [0xc9; 32]);
        assert!(parse(&receipt.to_uppercase()).is_err());
        assert!(parse(&receipt[..63]).is_err());
        assert!(Arguments::try_parse_from(fixed).is_err());
    }
}
