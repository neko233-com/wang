use clap::Args;
use std::path::PathBuf;
use wang_core::project_shards::pack::local::enroll_local_resource_partition_index;

#[derive(Args)]
pub struct Options {
    /// Dedicated absolute local directory containing the enrollment plan.
    #[arg(long)]
    source_root: PathBuf,
    /// Disjoint canonical store with a writer lock, shards and catalog.
    #[arg(long)]
    store: PathBuf,
    /// One plain direct TOML filename beneath --source-root.
    #[arg(long)]
    plan: String,
    /// Independently retained lowercase SHA-256 of the exact plan.
    #[arg(long, value_parser = parse_plan_pin)]
    plan_sha256: [u8; 32],
    /// Explicit expected stable resource namespace.
    #[arg(long)]
    namespace: String,
}

fn parse_plan_pin(value: &str) -> Result<[u8; 32], String> {
    const ERROR: &str = "plan-sha256 requires exactly 64 lowercase hexadecimal digits";
    if value.len() != 64 || !value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(ERROR.to_owned());
    }
    let mut out = [0; 32];
    for (offset, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[2 * offset..2 * offset + 2], 16).map_err(|_| ERROR.to_owned())?;
    }
    Ok(out)
}

pub fn run(options: Options) -> Result<(), String> {
    let enrollment = enroll_local_resource_partition_index(
        &options.source_root, &options.store, &options.plan, options.plan_sha256, &options.namespace,
    ).map_err(|error| format!("E_RESOURCE_PARTITION_INDEX: {error}"))?;
    let digest = enrollment.index.sha256().iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    println!("{}", serde_json::json!({
        "schema": "wang.resource-partition-index.result/1",
        "namespace": enrollment.index.index().namespace(),
        "partition_count": enrollment.index.index().rows().len(),
        "index_key": enrollment.key,
        "index_sha256": digest,
        "index_bytes": enrollment.index.bytes().len().to_string(),
        "newly_published_index_bytes": enrollment.newly_published_index_bytes.to_string(),
    }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_plan_pin;

    #[test]
    fn partition_plan_pin_requires_exact_lowercase_sha256() {
        assert_eq!(parse_plan_pin(&"a7".repeat(32)).unwrap(), [0xa7; 32]);
        assert!(parse_plan_pin(&"A7".repeat(32)).is_err());
        assert!(parse_plan_pin(&"0".repeat(63)).is_err());
    }
}
