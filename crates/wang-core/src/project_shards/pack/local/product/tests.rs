use super::*;
use crate::project_shards::{pack::validate_pack, ShardIndex, ShardSource, ShardSpan};
use std::cell::Cell;

const ZERO: &str = "0000000000000000000000000000000000000000000000000000000000000000";
fn plan() -> String {
    format!(r#"
version = 1
namespace = "studio.game"
[[groups]]
id = "01010101010101010101010101010101"
[[groups.assets]]
id = "11111111111111111111111111111111"
source = "maps/early.bin"
len = "2199023255552"
sha256 = "{ZERO}"
[[groups]]
id = "02020202020202020202020202020202"
[[groups.assets]]
id = "22222222222222222222222222222222"
source = "maps/peer.bin"
len = "7"
sha256 = "{ZERO}"
"#)
}

#[test]
fn explicit_resource_plan_validates_two_tib_virtual_extent_without_file_io() {
    let spec = ResourcePlan::parse(plan().as_bytes(), "resources.toml").unwrap();
    let groups = spec.borrow_groups();
    let lengths = validate_pack(&spec.namespace, &groups, None).unwrap();
    let boundary = 2u64 << 40;
    assert_eq!(lengths, [boundary, 7]);

    struct IndexedWitness<'a>(&'a Cell<usize>);
    impl ShardSource for IndexedWitness<'_> {
        fn read_exact_at(&mut self, shard: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
            assert_eq!((shard, offset, dst.len()), (1, 3, 1));
            dst[0] = 42;
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }
    let spans = [ShardSpan { logical_start: 0, len: lengths[0] },
        ShardSpan { logical_start: boundary, len: lengths[1] }];
    let index = ShardIndex::new(&spans).unwrap();
    let calls = Cell::new(0);
    let mut source = IndexedWitness(&calls);
    let mut byte = [0];
    index.read_exact_at(&mut source, boundary + 3, &mut byte).unwrap();
    assert_eq!(byte, [42]);
    assert_eq!(calls.get(), 1);
    assert!(index.read_exact_at(&mut source, u64::MAX, &mut byte).is_err());
    assert_eq!(calls.get(), 1);
}

#[test]
fn resource_plan_rejects_ambiguous_inputs_and_numeric_overflow() {
    assert_eq!(exact_len("18446744073709551615").unwrap(), u64::MAX);
    for bad in ["-1", "+1", "01", "1e9", "18446744073709551616"] {
        assert!(exact_len(bad).is_err());
    }
    let baseline = plan();
    for bad in [
        baseline.replace("maps/peer.bin", "maps/EARLY.BIN"),
        baseline.replace("maps/peer.bin", "maps"),
        baseline.replace("maps/early.bin", "Resources.TOML"),
        baseline.replace("maps/early.bin", "../early.bin"),
        baseline.replace("maps/early.bin", "maps//early.bin"),
        baseline.replace("maps/early.bin", "maps/./early.bin"),
        baseline.replace("maps/early.bin", "maps/COM1.bin"),
        baseline.replace("maps/early.bin", "maps/example:stream"),
        baseline.replace("maps/early.bin", "C:/evil.bin"),
        baseline.replace("maps/early.bin", "maps/."),
        baseline.replace("2199023255552", "2305843009213693952"),
        baseline.replace("02020202020202020202020202020202", "01010101010101010101010101010101"),
        baseline.replace("22222222222222222222222222222222", "00000000000000000000000000000000"),
        format!("mystery = true\n{baseline}"),
    ] {
        assert!(ResourcePlan::parse(bad.as_bytes(), "resources.toml").is_err(), "{bad}");
    }
    assert!(ResourcePlan::parse(baseline.as_bytes(), "sub/resources.toml").is_err());
    for bad in [r"C:relative", r"C:\", r"C:\asset\..\store", r"\\server\share", r"C:\asset\\extra"] {
        assert!(canonical_root_argument(Path::new(bad)).is_err(), "{bad}");
    }
    assert_eq!(canonical_root_argument(Path::new(r"C:\Fixture\Input")).unwrap(),
        PathBuf::from(r"\\?\C:\Fixture\Input"));
}

#[test]
fn shard_budget_is_per_group_and_preserves_default_extent_admission() {
    let input = plan().replace("2199023255552", "6").replace("len = \"7\"", "len = \"5\"");
    let cap = NonZeroU64::new(6).unwrap();
    let ordinary = ResourcePlan::parse(input.as_bytes(), "resources.toml").unwrap();
    let limited = ResourcePlan::parse_with_limit(input.as_bytes(), "resources.toml", Some(cap)).unwrap();
    assert_eq!(ordinary.namespace, limited.namespace);
    let lengths = validate_pack(&limited.namespace, &limited.borrow_groups(), None).unwrap();
    assert_eq!(lengths, [6, 5]);
    assert_eq!(lengths.iter().sum::<u64>(), 11);
    let grown = input.replace("len = \"6\"", "len = \"7\"");
    assert!(ResourcePlan::parse(grown.as_bytes(), "resources.toml").is_ok());
    let error = ResourcePlan::parse_with_limit(grown.as_bytes(), "resources.toml", Some(cap)).err().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert_eq!(error.to_string(),
        "resource shard group 01010101010101010101010101010101 requires 7 bytes, above max-shard-bytes 6");
}

#[test]
fn shard_budget_rejects_virtual_two_tib_before_payload_or_store_work() {
    let input = plan();
    let boundary = 2u64 << 40;
    let equal = NonZeroU64::new(boundary).unwrap();
    let below = NonZeroU64::new(boundary - 1).unwrap();
    assert!(ResourcePlan::parse_with_limit(input.as_bytes(), "resources.toml", Some(equal)).is_ok());
    let error = ResourcePlan::parse_with_limit(input.as_bytes(), "resources.toml", Some(below)).err().unwrap();
    assert_eq!(error.to_string(),
        "resource shard group 01010101010101010101010101010101 requires 2199023255552 bytes, above max-shard-bytes 2199023255551");
}

#[test]
fn pack_budget_checks_total_independently_of_shard_budget_without_file_io() {
    let input = plan().replace("2199023255552", "6").replace("len = \"7\"", "len = \"6\"");
    let admit = |shard: Option<u64>, pack: Option<u64>| ResourcePlan::parse_with_limits(input.as_bytes(), "resources.toml", ResourcePackLimits {
        max_shard_bytes: shard.and_then(NonZeroU64::new),
        max_pack_bytes: pack.and_then(NonZeroU64::new),
    });
    assert!(admit(None, None).is_ok());
    assert!(admit(Some(6), None).is_ok());
    assert!(admit(None, Some(12)).is_ok());
    assert!(admit(Some(6), Some(12)).is_ok());
    let err = admit(Some(6), Some(11)).err().unwrap();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert_eq!(err.to_string(), "resource pack requires 12 bytes, above max-pack-bytes 11");
    let err = admit(Some(5), Some(12)).err().unwrap();
    assert_eq!(err.to_string(),
        "resource shard group 01010101010101010101010101010101 requires 6 bytes, above max-shard-bytes 5");
}

#[test]
fn selected_partition_plan_requires_known_id_exact_scope_and_full_nonempty_membership() {
    let first = [0x11; 16];
    let last = [0x22; 16];
    let row = ResourcePartition { id: [1; 16], first, last, receipt_sha256: [2; 32], root_sha256: [3; 32] };
    let sibling = ResourcePartition { id: [2; 16], first: [0x30; 16], last: [0x3f; 16],
        receipt_sha256: [4; 32], root_sha256: [5; 32] };
    let encoded = encode_resource_partition_index("studio.game", &[row, sibling]).unwrap();
    let index = ResourcePartitionIndex::open("studio.game", encoded.sha256(), encoded.bytes()).unwrap();
    assert_eq!(select_partition(&index, [1; 16]).unwrap(), (0, &row));
    assert_eq!(select_partition(&index, [3; 16]).unwrap_err().kind(), io::ErrorKind::NotFound);
    let base = plan();
    let cap = NonZeroU64::new(2u64 << 40).unwrap();
    let admitted = |body: &str| ResourcePlan::parse_with_limit(body.as_bytes(), "resources.toml", Some(cap)).unwrap();
    assert!(check_partition_plan(&index, &row, &admitted(&base)).is_ok());
    assert!(check_partition_plan(&index, &row, &admitted(&base.replace("studio.game", "studio.other"))).is_err());
    assert!(check_partition_plan(&index, &row, &admitted(&base.replace(
        "22222222222222222222222222222222", "23232323232323232323232323232323",
    ))).is_err());
    assert!(check_partition_plan(&index, &row, &admitted(&base.replace(
        "11111111111111111111111111111111", "10101010101010101010101010101010",
    ))).is_err());
    assert!(check_partition_plan(&index, &row, &admitted("version=1\nnamespace=\"studio.game\"\ngroups=[]")).is_err());
}
