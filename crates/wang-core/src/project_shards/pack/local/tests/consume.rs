use super::*;
use crate::project_shards::pack::local::LocalResourceReader;

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn read_pinned_local_range_without_writer_or_unrelated_shard() {
    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_READ_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let a = [fp(A, b"first")];
    let b = [fp(B, b"abcdef")];
    let groups = [PackGroup { id: LEFT, assets: &a }, PackGroup { id: RIGHT, assets: &b }];
    let mut writer = LocalPackStore::open(&fixture.root).unwrap();
    let snapshot = writer.prepare(NS, &groups, None, |group, id| {
        Ok(Cursor::new(match (group, id) {
            (LEFT, A) => b"first".as_slice(),
            (RIGHT, B) => b"abcdef".as_slice(),
            _ => panic!("unexpected source"),
        }))
    }).unwrap();
    fixture.remember_snapshot(&snapshot);
    let receipt = writer.write_reuse_receipt(&snapshot.descriptor).unwrap();
    fixture.remember_receipt(&receipt);
    let (_, original_bytes) = fixture.inventory();
    assert!(original_bytes <= CAP);
    // Keep the exclusive writer open while the reader independently opens
    // root/catalog/shards. The reader cannot require the writer lock.
    let reader = LocalResourceReader::open(&fixture.root, NS, receipt.sha256).unwrap();
    assert!(LocalResourceReader::open(&fixture.root, NS, [0x55; 32]).is_err());
    let first = snapshot.descriptor.objects().next().unwrap();
    let peer = snapshot.descriptor.objects().nth(1).unwrap();
    let first_path = fixture.root.join(first.key());
    let peer_path = fixture.root.join(peer.key());
    let volume = writer.files.shards.id.volume;
    let peer_id = verify(&peer_path, volume, peer).unwrap();
    let first_id = verify(&first_path, volume, first).unwrap();
    assert_eq!(fixture.files.borrow().get(&first_path), Some(&first_id));
    // Remove only this newly created, identified unrelated fixture object.
    fs::remove_file(&first_path).unwrap();
    let before = fixture.inventory();
    let range = reader.read_asset_range(B, 1, 3, 6).unwrap();
    assert_eq!(range.bytes, b"bcd");
    assert_eq!(range.verified_shard_bytes, 6);
    assert_eq!(verify(&peer_path, volume, peer).unwrap(), peer_id);
    assert!(reader.read_asset_range(B, 1, 3, 5).is_err());
    assert!(reader.read_asset_range(B, 5, 2, 6).is_err());
    assert!(!first_path.exists());
    assert_eq!(fixture.inventory(), before);
    // Wrong bytes outside the requested part still invalidate the receipt.
    fs::write(&peer_path, b"abcdeZ").unwrap();
    assert!(reader.read_asset_range(B, 1, 3, 6).is_err());
    assert_eq!(fixture.inventory(), before);
    drop(reader);
    drop(writer);
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned residue remains");
}

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn held_local_session_reuses_same_handle_and_releases_exact_owned_shards() {
    use crate::project_shards::pack::local::LocalResourceReadKind::{ReusedHeld, VerifiedNow};
    use std::{io::{Seek, SeekFrom, Write}, os::windows::fs::OpenOptionsExt};

    fn mutate_owned(path: &Path, expected: Identity, byte: u8) {
        let mut file = file_options(0).read(true).write(true).open(path).unwrap();
        assert_eq!(identify(&file, false).unwrap(), expected);
        let len = file.metadata().unwrap().len();
        file.seek(SeekFrom::Start(len - 1)).unwrap();
        file.write_all(&[byte]).unwrap();
        file.flush().unwrap();
        assert_eq!(identify(&file, false).unwrap(), expected);
        assert_eq!(file.metadata().unwrap().len(), len);
    }

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_SESSION_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let a = [fp(A, b"first")];
    let b = [fp(B, b"abcdef")];
    let groups = [PackGroup { id: LEFT, assets: &a }, PackGroup { id: RIGHT, assets: &b }];
    let mut writer = LocalPackStore::open(&fixture.root).unwrap();
    let snapshot = writer.prepare(NS, &groups, None, |group, id| {
        Ok(Cursor::new(match (group, id) {
            (LEFT, A) => b"first".as_slice(),
            (RIGHT, B) => b"abcdef".as_slice(),
            _ => panic!("unexpected source"),
        }))
    }).unwrap();
    fixture.remember_snapshot(&snapshot);
    let receipt = writer.write_reuse_receipt(&snapshot.descriptor).unwrap();
    fixture.remember_receipt(&receipt);
    let before = fixture.inventory();
    assert!(before.1 <= 4096);

    let left = fixture.root.join(snapshot.descriptor.objects().next().unwrap().key());
    let right = fixture.root.join(snapshot.descriptor.objects().nth(1).unwrap().key());
    let left_id = fixture.files.borrow()[&left];
    let right_id = fixture.files.borrow()[&right];
    let reader = LocalResourceReader::open(&fixture.root, NS, receipt.sha256).unwrap();
    let mut session = reader.begin_range_session(6);
    let first = session.read_asset_range(B, 1, 2).unwrap();
    let second = session.read_asset_range(B, 3, 2).unwrap();
    assert_eq!((first.kind, first.verified_shard_bytes), (VerifiedNow, 6));
    assert_eq!(first.bytes, b"bc");
    assert_eq!((second.kind, second.verified_shard_bytes), (ReusedHeld, 0));
    assert_eq!(second.bytes, b"de");
    // Intent-only Win32 opens, never deleting or rewriting the retained leaf.
    assert_eq!(file_options(FILE_SHARE_READ).write(true).open(&right).unwrap_err().raw_os_error(), Some(32));
    let mut delete_probe = file_options(FILE_SHARE_READ);
    delete_probe.access_mode(0x0001_0000); // DELETE access, neither unlink nor disposition
    assert_eq!(delete_probe.open(&right).unwrap_err().raw_os_error(), Some(32));

    mutate_owned(&left, left_id, b'Z');
    assert!(session.read_asset_range(A, 0, 2).is_err());
    assert_eq!(session.read_asset_range(B, 0, 1).unwrap().kind, ReusedHeld);
    session.clear();
    mutate_owned(&right, right_id, b'Z');
    assert!(session.read_asset_range(B, 1, 2).is_err());
    assert_eq!(fixture.inventory(), before);

    drop(session);
    drop(reader);
    drop(writer);
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned residue remains");
}

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn partitioned_local_reader_opens_only_selected_child() {
    use crate::project_shards::pack::{encode_resource_partition_index, ResourcePartition};
    use crate::project_shards::pack::local::PartitionedLocalResourceReader;

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_PARTITION_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let b = [fp(B, b"abcdef")];
    let mut writer = LocalPackStore::open(&fixture.root).unwrap();
    let snapshot = writer.prepare(NS, &[PackGroup { id: RIGHT, assets: &b }], None, |group, id| {
        assert_eq!((group, id), (RIGHT, B));
        Ok(Cursor::new(b"abcdef".as_slice()))
    }).unwrap();
    fixture.remember_snapshot(&snapshot);
    let receipt = writer.write_reuse_receipt(&snapshot.descriptor).unwrap();
    fixture.remember_receipt(&receipt);
    let before = fixture.inventory();
    assert!(before.1 <= 2048);

    let absent = ResourcePartition { id: LEFT, first: A, last: A,
        receipt_sha256: [0x38; 32], root_sha256: [0x39; 32] };
    let present = ResourcePartition { id: RIGHT, first: B, last: B,
        receipt_sha256: receipt.sha256, root_sha256: snapshot.descriptor.root().digest() };
    let index = encode_resource_partition_index(NS, &[absent, present]).unwrap();
    let reader = PartitionedLocalResourceReader::open(&fixture.root, NS, index.sha256(), index.bytes()).unwrap();
    let got = reader.read_asset_range(B, 1, 3, 6).unwrap();
    assert_eq!(got.bytes, b"bcd");
    assert_eq!(got.verified_shard_bytes, 6);
    assert!(reader.read_asset_range(A, 0, 1, 6).is_err());
    assert_eq!(reader.read_asset_range([17; 16], 0, 1, 6).err().unwrap().kind(), io::ErrorKind::NotFound);
    assert!(reader.read_asset_range(B, 0, 1, 5).is_err());
    assert_eq!(fixture.inventory(), before);
    drop(reader);
    drop(writer);
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned residue remains");
}

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn selected_partition_updates_one_child_with_absent_sibling_and_peer_source() {
    use crate::project_shards::pack::{encode_resource_partition_index, ResourcePartition, ResourcePartitionIndex};
    use crate::project_shards::pack::local::{prepare_local_resource_partition_update, PartitionedLocalResourceReader};
    use std::num::NonZeroU64;

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_PARTITION_UPDATE_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let input = parent.join("partition-update-input");
    fs::create_dir(&input).unwrap();
    let input_id = HeldDir::open(input.clone()).unwrap().id;
    let a = [fp(A, b"first")];
    let b = [fp(B, b"abcdef")];
    let groups = [PackGroup { id: LEFT, assets: &a }, PackGroup { id: RIGHT, assets: &b }];
    let (base, prior_receipt) = {
        let mut writer = LocalPackStore::open(&fixture.root).unwrap();
        let base = writer.prepare(NS, &groups, None, |group, id| {
            Ok(Cursor::new(match (group, id) {
                (LEFT, A) => b"first".as_slice(),
                (RIGHT, B) => b"abcdef".as_slice(),
                _ => panic!("unexpected baseline source"),
            }))
        }).unwrap();
        fixture.remember_snapshot(&base);
        let receipt = writer.write_reuse_receipt(&base.descriptor).unwrap();
        fixture.remember_receipt(&receipt);
        (base, receipt)
    };
    let selected_id = [0x51; 16];
    let row = ResourcePartition { id: selected_id, first: A, last: B,
        receipt_sha256: prior_receipt.sha256, root_sha256: base.descriptor.root().digest() };
    let sibling = ResourcePartition { id: [0x52; 16], first: [0x30; 16], last: [0x39; 16],
        receipt_sha256: [0x80; 32], root_sha256: [0x81; 32] };
    let prior_bytes = encode_resource_partition_index(NS, &[row, sibling]).unwrap();
    let prior = ResourcePartitionIndex::open(NS, prior_bytes.sha256(), prior_bytes.bytes()).unwrap();
    let old_reader = PartitionedLocalResourceReader::open(&fixture.root, NS, prior_bytes.sha256(), prior_bytes.bytes()).unwrap();
    let cap = NonZeroU64::new(6).unwrap();

    let source = OwnedSource::create(&input, "first.bin", b"first!");
    assert!(!input.join("peer.bin").exists());
    let digest_a = hex::encode(fp(A, b"first!").digest);
    let digest_b = hex::encode(b[0].digest);
    let plan_text = format!(r#"version = 1
namespace = "studio.game"
[[groups]]
id = "01010101010101010101010101010101"
[[groups.assets]]
id = "0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b"
source = "first.bin"
len = "6"
sha256 = "{digest_a}"
[[groups]]
id = "02020202020202020202020202020202"
[[groups.assets]]
id = "16161616161616161616161616161616"
source = "peer.bin"
len = "6"
sha256 = "{digest_b}"
"#);
    let outside_plan = plan_text.replace("16161616161616161616161616161616", "17171717171717171717171717171717");
    let plan_file = OwnedSource::create(&input, "assets.toml", outside_plan.as_bytes());
    let absent_store = parent.join("no-store");
    let before = fixture.inventory();
    let validation = prepare_local_resource_partition_update(&input, &absent_store, "assets.toml", &prior, selected_id, cap)
        .err().unwrap();
    assert_eq!(validation.to_string(), "resource partition plan escapes its assigned interval or is empty");
    assert!(!absent_store.exists());
    assert_eq!(fixture.inventory(), before);

    plan_file.replace_bytes(plan_text.as_bytes());
    let wrong_root = ResourcePartition { root_sha256: sibling.root_sha256, ..row };
    let wrong_index = encode_resource_partition_index(NS, &[wrong_root, sibling]).unwrap();
    let wrong_prior = ResourcePartitionIndex::open(NS, wrong_index.sha256(), wrong_index.bytes()).unwrap();
    let bad_prior = prepare_local_resource_partition_update(&input, &fixture.root, "assets.toml", &wrong_prior, selected_id, cap)
        .err().unwrap();
    assert_eq!(bad_prior.to_string(), "resource partition child namespace or root pin mismatch");
    assert_eq!(fixture.inventory(), before);

    source.replace_bytes(b"FIRST!");
    assert!(prepare_local_resource_partition_update(&input, &fixture.root, "assets.toml", &prior, selected_id, cap).is_err());
    assert_eq!(fixture.inventory(), before);
    assert_eq!(old_reader.read_asset_range(A, 0, 5, 6).unwrap().bytes, b"first");
    source.replace_bytes(b"first!");

    let volume = fixture.dirs[0].1.volume;
    let peer = base.descriptor.objects().nth(1).unwrap();
    let peer_path = fixture.root.join(peer.key());
    let peer_id = verify(&peer_path, volume, peer).unwrap();
    let old_receipt_path = fixture.root.join(&prior_receipt.key);
    let old_receipt = ShardObject { digest: prior_receipt.sha256, len: prior_receipt.len };
    let old_receipt_id = verify(&old_receipt_path, volume, old_receipt).unwrap();
    let updated = prepare_local_resource_partition_update(&input, &fixture.root, "assets.toml", &prior, selected_id, cap).unwrap();
    fixture.remember_snapshot(&updated.selected.snapshot);
    fixture.remember_receipt(&updated.selected.reuse);
    assert_eq!(updated.selected.snapshot.disk.newly_published_shard_bytes, 6);
    assert_eq!(updated.selected.snapshot.disk.verified_retained_shards, 1);
    assert_eq!(updated.selected.snapshot.disk.verified_retained_shard_bytes, 6);
    assert_eq!(updated.selected.snapshot.descriptor.objects().nth(1), Some(peer));
    assert_eq!(verify(&peer_path, volume, peer).unwrap(), peer_id);
    assert_eq!(verify(&old_receipt_path, volume, old_receipt).unwrap(), old_receipt_id);
    assert!(!input.join("peer.bin").exists());
    let (_, disk) = fixture.inventory();
    assert!(disk + plan_text.len() as u64 + 6 <= 4096);

    let next = ResourcePartitionIndex::open(NS, updated.index.sha256(), updated.index.bytes()).unwrap();
    assert_ne!(updated.index.sha256(), prior_bytes.sha256());
    assert_eq!(next.rows()[0], ResourcePartition {
        root_sha256: updated.selected.snapshot.descriptor.root().digest(),
        receipt_sha256: updated.selected.reuse.sha256, ..row
    });
    assert_eq!(next.rows()[1], sibling);
    let old_wire = prior_bytes.bytes();
    let new_wire = updated.index.bytes();
    // Compare the whole sibling row and both selected stable interval+ID fields
    // in the actual canonical bytes, not just equality of decoded objects.
    assert_eq!(&old_wire[old_wire.len() - 112..], &new_wire[new_wire.len() - 112..]);
    assert_eq!(&old_wire[..old_wire.len() - 176], &new_wire[..new_wire.len() - 176]);
    assert_eq!(old_reader.read_asset_range(A, 0, 5, 6).unwrap().bytes, b"first");
    let new_reader = PartitionedLocalResourceReader::open(&fixture.root, NS, updated.index.sha256(), new_wire).unwrap();
    assert_eq!(new_reader.read_asset_range(A, 0, 6, 6).unwrap().bytes, b"first!");
    assert_eq!(new_reader.read_asset_range(B, 1, 3, 6).unwrap().bytes, b"bcd");
    assert!(new_reader.read_asset_range([0x30; 16], 0, 1, 6).is_err());
    assert!(!fixture.root.join(CATALOG).join(format!("{}.receipt", hex::encode(sibling.receipt_sha256))).exists());

    drop(new_reader);
    drop(old_reader);
    drop(plan_file);
    drop(source);
    assert_eq!(HeldDir::open(input.clone()).unwrap().id, input_id);
    fs::remove_dir(&input).unwrap();
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned residue remains");
}
