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
