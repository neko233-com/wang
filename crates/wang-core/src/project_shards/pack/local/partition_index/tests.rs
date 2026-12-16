use super::*;
use std::io::Cursor;

fn rows(count: u16) -> String {
    let mut plan = String::from("version=1\nnamespace=\"studio.game\"\n");
    for id in 0..count {
        plan.push_str(&format!("[[partitions]]\nfirst=\"{id:032x}\"\nlast=\"{id:032x}\"\nid=\"{id:032x}\"\nreceipt_sha256=\"{id:064x}\"\nroot_sha256=\"{id:064x}\"\n"));
    }
    plan
}

#[test]
fn partition_enrollment_requires_pinned_scope_order_and_bounded_metadata() {
    let body = rows(256);
    let pin = Sha256::digest(body.as_bytes()).into();
    let (encoded, index) = admit_plan(body.as_bytes(), pin, "studio.game").unwrap();
    assert_eq!(index.rows().len(), 256);
    assert!(encoded.bytes().len() < 32 * 1024);
    assert!(admit_plan(body.as_bytes(), [0x42; 32], "studio.game").is_err());
    assert!(admit_plan(body.as_bytes(), pin, "studio.other").is_err());
    let exceeded = rows(257);
    assert!(admit_plan(exceeded.as_bytes(), Sha256::digest(exceeded.as_bytes()).into(), "studio.game").is_err());
    let unknown = format!("active=true\n{}", rows(1));
    assert!(admit_plan(unknown.as_bytes(), Sha256::digest(unknown.as_bytes()).into(), "studio.game").is_err());
    let overlap = rows(2).replace("first=\"00000000000000000000000000000001\"", "first=\"00000000000000000000000000000000\"");
    assert!(admit_plan(overlap.as_bytes(), Sha256::digest(overlap.as_bytes()).into(), "studio.game").is_err());
}

#[test]
fn partition_metadata_bounds_refuse_before_read_and_require_exact_eof() {
    struct NeverRead;
    impl Read for NeverRead {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> { panic!("budget must refuse before reading") }
    }
    assert!(read_exact_bytes(NeverRead, MAX_PARTITION_INDEX_BYTES as u64 + 1, MAX_PARTITION_INDEX_BYTES).is_err());
    assert!(read_exact_bytes(Cursor::new(b"ab"), 3, 4).is_err());
    assert!(read_exact_bytes(Cursor::new(b"abc"), 2, 4).is_err());
    assert_eq!(read_exact_bytes(Cursor::new(b"abc"), 3, 4).unwrap(), b"abc");
}
