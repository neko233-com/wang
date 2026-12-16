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
