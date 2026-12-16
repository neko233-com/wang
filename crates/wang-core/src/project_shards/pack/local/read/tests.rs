use super::*;
use crate::project_shards::pack::{finish, AssetFingerprint, GroupRecord, PackStats};
use sha2::{Digest, Sha256};
use std::{cell::Cell, io::Cursor};

const NS: &str = "studio.game";
const FIRST: AssetId = [1; 16];
const PEER: AssetId = [2; 16];
const PREFIX: u64 = 2 << 40;

fn virtual_pack() -> PackDescriptor {
    let digest = Sha256::digest(b"abcdef").into();
    finish(NS, vec![
        GroupRecord { id: [11; 16], assets: vec![AssetFingerprint {
            id: FIRST, len: PREFIX, digest: [0x55; 32],
        }], object: ShardObject { digest: [0x77; 32], len: PREFIX } },
        GroupRecord { id: [12; 16], assets: vec![AssetFingerprint {
            id: PEER, len: 6, digest,
        }], object: ShardObject { digest, len: 6 } },
    ], PackStats::default()).unwrap().descriptor
}

#[test]
fn read_selected_after_virtual_two_tib_prefix_only_opens_tiny_peer() {
    let descriptor = virtual_pack();
    let root = CatalogRoot::open(NS, descriptor.root().digest(), descriptor.root().bytes()).unwrap();
    let objects: Vec<_> = descriptor.objects().collect();
    let fetched = Cell::new(0);
    let opened = Cell::new(0);
    let result = read_selected(&root, &objects, PEER, 2, 3, 6, |digest, scratch| {
        let page = &descriptor.pages()[1];
        assert_eq!(*digest, page.digest());
        scratch[..page.bytes().len()].copy_from_slice(page.bytes());
        fetched.set(fetched.get() + 1);
        Ok(page.bytes().len())
    }, |object| {
        assert_eq!(object, objects[1]);
        opened.set(opened.get() + 1);
        Ok(Cursor::new(b"abcdef".as_slice()))
    }).unwrap();
    assert_eq!(result.bytes, b"cde");
    assert_eq!(result.verified_shard_bytes, 6);
    assert_eq!((fetched.get(), opened.get()), (1, 1));
}

#[test]
fn reader_budget_and_bounds_refuse_before_payload_open() {
    let descriptor = virtual_pack();
    let root = CatalogRoot::open(NS, descriptor.root().digest(), descriptor.root().bytes()).unwrap();
    let objects: Vec<_> = descriptor.objects().collect();
    for (asset, offset, len, budget) in [(FIRST, PREFIX - 1, 1, 6), (PEER, u64::MAX, 2, 6),
        (PEER, 0, MAX_LOCAL_RESOURCE_RANGE_BYTES + 1, 6), (PEER, 0, 1, 5)] {
        assert!(read_selected(&root, &objects, asset, offset, len, budget, |digest, scratch| {
            let page = descriptor.pages().iter().find(|page| &page.digest() == digest).unwrap();
            scratch[..page.bytes().len()].copy_from_slice(page.bytes());
            Ok(page.bytes().len())
        }, |_| -> io::Result<Cursor<Vec<u8>>> { panic!("invalid range must not open any payload") }).is_err());
    }
}

#[test]
fn partitioned_disk_read_rejects_unbounded_or_noncanonical_arguments_before_store() {
    let invalid_store = Path::new("intentionally-relative-store");
    let pin = "0b".repeat(32);
    let uppercase_pin = pin.to_uppercase();
    let id = "16".repeat(16);
    let request = |pin, id, offset, length, budget| {
        read_local_resource_partition_range(invalid_store, "studio.game", pin, id, offset, length, budget)
            .err().expect("every request must fail on invalid arguments or the deliberately invalid root")
    };
    assert_eq!(request(&pin, &id, "0", "3", "6").to_string(), "resource root must be a dedicated absolute ordinary local directory");
    for (offset, length) in [("0", "1048577"), ("18446744073709551615", "1")] {
        assert_eq!(request(&pin, &id, offset, length, "6").to_string(), "invalid bounded resource output range");
    }
    assert_eq!(request(&pin, &id, "0", "3", "06").to_string(), "resource size must be a canonical decimal u64 string");
    assert_eq!(request(&pin, &id, "0", "3", "18446744073709551616").to_string(), "resource size does not fit u64");
    assert_eq!(request(&uppercase_pin, &id, "0", "3", "6").to_string(), "resource IDs and SHA-256 pins require exact lowercase hex");
    assert_eq!(request(&pin, "16", "0", "3", "6").to_string(), "resource IDs and SHA-256 pins require exact lowercase hex");
}
