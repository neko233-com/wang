use super::*;
use crate::project_shards::pack::{finish, AssetFingerprint, GroupRecord, PackDescriptor, PackStats};
use sha2::{Digest, Sha256};
use std::{cell::Cell, io::Cursor};

const NS: &str = "studio.game";
const EARLY: AssetId = [1; 16];
const LATE: AssetId = [2; 16];
const TWO_TIB: u64 = 2 << 40;

fn tiny_descriptor(large_prefix: bool) -> PackDescriptor {
    let group = |group, id, bytes: &[u8], len| {
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        GroupRecord {
            id: group,
            assets: vec![AssetFingerprint { id, len, digest }],
            object: ShardObject { digest, len },
        }
    };
    finish(NS, vec![
        group([11; 16], EARLY, b"12345", if large_prefix { TWO_TIB } else { 5 }),
        group([12; 16], LATE, b"abcdef", 6),
    ], PackStats::default()).unwrap().descriptor
}

#[test]
fn held_session_rebases_virtual_two_tib_and_reuses_without_open_or_hash() {
    let pack = tiny_descriptor(true);
    let directory = CatalogRoot::open(NS, pack.root().digest(), pack.root().bytes()).unwrap();
    let objects: Vec<_> = pack.objects().collect();
    let mut held = None;
    let opens = Cell::new(0);
    let page_fetches = Cell::new(0);
    let checks = Cell::new(0);
    let mut range = |asset, offset, length, budget| {
        read_with_held(&directory, &objects, &mut held, asset, offset, length, budget,
            |digest, scratch| {
                let page = pack.pages().iter().find(|page| &page.digest() == digest).unwrap();
                page_fetches.set(page_fetches.get() + 1);
                scratch[..page.bytes().len()].copy_from_slice(page.bytes());
                Ok(page.bytes().len())
            }, |object| {
                assert_eq!(object, objects[1]);
                opens.set(opens.get() + 1);
                Ok((Cursor::new(b"abcdef".as_slice()), 7))
            }, |_, id, object| {
                assert_eq!((id, object), (7, objects[1]));
                checks.set(checks.get() + 1);
                Ok(())
            })
    };
    assert!(range(EARLY, TWO_TIB - 1, 1, 6).is_err());
    assert!(range(LATE, 0, 1, 5).is_err());
    assert!(range(LATE, u64::MAX, 2, 6).is_err());
    assert_eq!((opens.get(), checks.get()), (0, 0));

    let empty = range(LATE, 6, 0, 0).unwrap();
    assert!(empty.bytes.is_empty());
    assert_eq!((empty.kind, empty.verified_shard_bytes), (LocalResourceReadKind::NoPayload, 0));
    assert_eq!(opens.get(), 0);

    let first = range(LATE, 2, 3, 6).unwrap();
    let second = range(LATE, 0, 2, 6).unwrap();
    assert_eq!(first.bytes, b"cde");
    assert_eq!(second.bytes, b"ab");
    assert_eq!((first.kind, first.verified_shard_bytes), (LocalResourceReadKind::VerifiedNow, 6));
    assert_eq!((second.kind, second.verified_shard_bytes), (LocalResourceReadKind::ReusedHeld, 0));
    assert_eq!((opens.get(), page_fetches.get(), checks.get()), (1, 5, 3));
}

#[test]
fn held_session_preserves_incumbent_on_failed_switch_and_reopens_after_hit_fault() {
    let pack = tiny_descriptor(false);
    let directory = CatalogRoot::open(NS, pack.root().digest(), pack.root().bytes()).unwrap();
    let objects: Vec<_> = pack.objects().collect();
    let mut held = None;
    // 0: candidate missing; 1: candidate corrupt; 2: candidate valid.
    let early_mode = Cell::new(0);
    let fault = Cell::new(false);
    let opens = Cell::new(0);
    let mut range = |asset| {
        read_with_held(&directory, &objects, &mut held, asset, 1, 2, 6,
            |digest, scratch| {
                let page = pack.pages().iter().find(|page| &page.digest() == digest).unwrap();
                scratch[..page.bytes().len()].copy_from_slice(page.bytes());
                Ok(page.bytes().len())
            }, |object| {
                opens.set(opens.get() + 1);
                if object == objects[1] {
                    return Ok((Cursor::new(b"abcdef".as_slice()), 2));
                }
                assert_eq!(object, objects[0]);
                match early_mode.get() {
                    0 => Err(io::Error::from(io::ErrorKind::NotFound)),
                    1 => Ok((Cursor::new(b"1234Z".as_slice()), 1)),
                    _ => Ok((Cursor::new(b"12345".as_slice()), 1)),
                }
            }, |_, id, _| {
                if id == 2 && fault.get() { return Err(invalid("simulated held identity fault")); }
                Ok(())
            })
    };
    assert_eq!(range(LATE).unwrap().kind, LocalResourceReadKind::VerifiedNow);
    assert_eq!(range(EARLY).unwrap_err().kind(), io::ErrorKind::NotFound);
    assert_eq!(range(LATE).unwrap().kind, LocalResourceReadKind::ReusedHeld);
    early_mode.set(1);
    assert_eq!(range(EARLY).unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(range(LATE).unwrap().kind, LocalResourceReadKind::ReusedHeld);
    fault.set(true);
    assert!(range(LATE).is_err());
    assert_eq!(opens.get(), 3);
    fault.set(false);
    assert_eq!(range(LATE).unwrap().kind, LocalResourceReadKind::VerifiedNow);
    early_mode.set(2);
    let switch = range(EARLY).unwrap();
    assert_eq!(switch.bytes, b"23");
    assert_eq!((switch.kind, switch.verified_shard_bytes), (LocalResourceReadKind::VerifiedNow, 5));
    assert_eq!((range(LATE).unwrap().kind, opens.get()), (LocalResourceReadKind::VerifiedNow, 6));
}
