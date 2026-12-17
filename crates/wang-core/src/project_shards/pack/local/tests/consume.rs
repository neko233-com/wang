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

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn enroll_partition_index_add_only_and_reopen_without_writer_or_children() {
    use crate::project_shards::pack::local::{
        enroll_local_resource_partition_index, open_local_resource_partition_index,
    };
    use std::io::{Seek, SeekFrom, Write};

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_PARTITION_INDEX_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let source = parent.join("partition-index-input");
    fs::create_dir(&source).unwrap();
    let source_id = HeldDir::open(source.clone()).unwrap().id;
    let first = [fp(A, b"first")];
    let second = [fp(B, b"abcdef")];
    let (left, right, left_receipt, right_receipt) = {
        let mut store = LocalPackStore::open(&fixture.root).unwrap();
        let left = store.prepare(NS, &[PackGroup { id: LEFT, assets: &first }], None, |_, _| Ok(Cursor::new(b"first".as_slice()))).unwrap();
        let right = store.prepare(NS, &[PackGroup { id: RIGHT, assets: &second }], None, |_, _| Ok(Cursor::new(b"abcdef".as_slice()))).unwrap();
        fixture.remember_snapshot(&left);
        fixture.remember_snapshot(&right);
        let a = store.write_reuse_receipt(&left.descriptor).unwrap();
        let b = store.write_reuse_receipt(&right.descriptor).unwrap();
        fixture.remember_receipt(&a);
        fixture.remember_receipt(&b);
        (left, right, a, b)
    };
    let child_a = left.descriptor.objects().next().unwrap();
    let child_b = right.descriptor.objects().next().unwrap();
    let held_a = file_options(0).read(true).open(fixture.root.join(child_a.key())).unwrap();
    let held_b = file_options(0).read(true).open(fixture.root.join(child_b.key())).unwrap();
    for object in [child_a, child_b] {
        assert_eq!(file_options(FILE_SHARE_READ).read(true).open(fixture.root.join(object.key())).unwrap_err().raw_os_error(), Some(32));
    }
    let plan_text = format!(r#"version = 1
namespace = "studio.game"
[[partitions]]
first = "{first}"
last = "{first}"
id = "{left}"
receipt_sha256 = "{left_receipt}"
root_sha256 = "{left_root}"
[[partitions]]
first = "{second}"
last = "{second}"
id = "{right}"
receipt_sha256 = "{right_receipt}"
root_sha256 = "{right_root}"
"#,
        first=hex::encode(A), second=hex::encode(B), left=hex::encode(LEFT), right=hex::encode(RIGHT),
        left_receipt=hex::encode(left_receipt.sha256), right_receipt=hex::encode(right_receipt.sha256),
        left_root=hex::encode(left.descriptor.root().digest()), right_root=hex::encode(right.descriptor.root().digest()));
    let plan_file = OwnedSource::create(&source, "partitions.toml", plan_text.as_bytes());
    let plan_pin = Sha256::digest(plan_text.as_bytes()).into();
    let missing_store = parent.join("missing");
    let refusal = enroll_local_resource_partition_index(&source, &missing_store, "partitions.toml", [0; 32], NS).err().unwrap();
    assert_eq!(refusal.to_string(), "partition enrollment plan digest mismatch");
    assert!(!missing_store.exists());
    let wrong_root = plan_text.replace(&hex::encode(left.descriptor.root().digest()), &hex::encode([0x75; 32]));
    plan_file.replace_bytes(wrong_root.as_bytes());
    assert!(enroll_local_resource_partition_index(&source, &fixture.root, "partitions.toml", Sha256::digest(wrong_root.as_bytes()).into(), NS).is_err());
    plan_file.replace_bytes(plan_text.as_bytes());

    let first = enroll_local_resource_partition_index(&source, &fixture.root, "partitions.toml", plan_pin, NS).unwrap();
    assert_eq!(first.index.index().rows().len(), 2);
    let sha = first.index.sha256();
    let path = fixture.root.join(&first.key);
    let size = first.index.bytes().len() as u64;
    assert_eq!(first.key, format!("catalog/{}.parts", hex::encode(sha)));
    assert_eq!(first.newly_published_index_bytes, size);
    fixture.remember_verified(path.clone(), sha, size);
    let id = fixture.files.borrow()[&path];
    let repeated = enroll_local_resource_partition_index(&source, &fixture.root, "partitions.toml", plan_pin, NS).unwrap();
    assert_eq!(repeated.newly_published_index_bytes, 0);
    assert_eq!(repeated.index.bytes(), first.index.bytes());
    assert_eq!(verify(&path, id.volume, ShardObject { digest: sha, len: size }).unwrap(), id);
    drop(held_a);
    drop(held_b);

    let writer = LocalPackStore::open(&fixture.root).unwrap();
    let child_lock = file_options(0).read(true).open(fixture.root.join(&left_receipt.key)).unwrap();
    let opened = open_local_resource_partition_index(&fixture.root, NS, sha).unwrap();
    assert_eq!(opened.bytes(), first.index.bytes());
    assert!(open_local_resource_partition_index(&fixture.root, "studio.other", sha).is_err());
    drop(child_lock);
    drop(writer);
    let unchanged = fixture.inventory();
    assert!(unchanged.1 + plan_text.len() as u64 <= 4096);

    let mut wrong = first.index.bytes().to_vec();
    *wrong.last_mut().unwrap() ^= 1;
    {
        let mut file = file_options(0).read(true).write(true).open(&path).unwrap();
        assert_eq!(identify(&file, false).unwrap(), id);
        file.seek(SeekFrom::Start(size - 1)).unwrap();
        file.write_all(&wrong[wrong.len() - 1..]).unwrap();
        assert_eq!(identify(&file, false).unwrap(), id);
    }
    assert!(open_local_resource_partition_index(&fixture.root, NS, sha).is_err());
    assert!(enroll_local_resource_partition_index(&source, &fixture.root, "partitions.toml", plan_pin, NS).is_err());
    assert_eq!(verify(&path, id.volume, ShardObject { digest: Sha256::digest(&wrong).into(), len: size }).unwrap(), id);
    assert_eq!(fixture.inventory(), unchanged);

    drop(plan_file);
    assert_eq!(HeldDir::open(source.clone()).unwrap().id, source_id);
    fs::remove_dir(&source).unwrap();
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned residue remains");
}

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn publish_one_pinned_partition_revision_without_replacing_parent_or_incumbent() {
    use crate::project_shards::pack::{encode_resource_partition_index, ResourcePartition};
    use crate::project_shards::pack::local::{
        open_local_resource_partition_index, publish_local_resource_partition_revision,
        read_local_resource_partition_range,
    };
    use std::io::{Seek, SeekFrom, Write};

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_PARTITION_REVISION_DIR");
    let (old, new, sibling, parent, sibling_receipt_key) = {
        let mut writer = LocalPackStore::open(&fixture.root).unwrap();
        let mut child = |group, asset, bytes: &[u8]| {
            let fingerprint = [fp(asset, bytes)];
            let pack = writer.prepare(NS, &[PackGroup { id: group, assets: &fingerprint }],
                None, |_, _| Ok(Cursor::new(bytes))).unwrap();
            fixture.remember_snapshot(&pack);
            let receipt = writer.write_reuse_receipt(&pack.descriptor).unwrap();
            fixture.remember_receipt(&receipt);
            let object = pack.descriptor.objects().next().unwrap();
            (ResourcePartition { id: group, first: asset, last: asset,
                receipt_sha256: receipt.sha256, root_sha256: pack.descriptor.root().digest() },
                object, receipt.key)
        };
        let (old, _, _) = child(LEFT, A, b"first");
        let (new, new_payload, _) = child(LEFT, A, b"first!");
        let (sibling, _, sibling_receipt_key) = child(RIGHT, B, b"peer");
        let parent = encode_resource_partition_index(NS, &[old, sibling]).unwrap();
        let leaf = writer.files.metadata(parent.bytes(), parent.sha256(), "parts").unwrap();
        fixture.remember_verified(fixture.root.join(CATALOG).join(leaf), parent.sha256(),
            parent.bytes().len() as u64);
        (old, (new, new_payload), sibling, parent, sibling_receipt_key)
    };
    let (new, new_payload) = new;
    let candidate = encode_resource_partition_index(NS, &[new, sibling]).unwrap();
    let altered_sibling = encode_resource_partition_index(NS, &[new, ResourcePartition {
        receipt_sha256: [0x75; 32], ..sibling
    }]).unwrap();
    let altered_interval = encode_resource_partition_index(NS, &[ResourcePartition {
        last: [0x0c; 16], ..new
    }, sibling]).unwrap();
    let leaf = |pin| fixture.root.join(CATALOG).join(format!("{}.parts", hex::encode(pin)));
    let publish = |parent, candidate, bytes: &[u8]| {
        publish_local_resource_partition_revision(&fixture.root, NS, parent, LEFT, candidate, bytes)
    };
    let before = fixture.inventory();
    assert!(publish([0x72; 32], candidate.sha256(), candidate.bytes()).is_err());
    assert!(publish(parent.sha256(), [0x73; 32], candidate.bytes()).is_err());
    let invalid_child = encode_resource_partition_index(NS, &[ResourcePartition {
        root_sha256: old.root_sha256, ..new
    }, sibling]).unwrap();
    for invalid in [&altered_sibling, &altered_interval, &invalid_child] {
        assert!(publish(parent.sha256(), invalid.sha256(), invalid.bytes()).is_err());
        assert!(!leaf(invalid.sha256()).exists());
    }
    assert_eq!(fixture.inventory(), before);
    assert!(!leaf(candidate.sha256()).exists());

    // Prove neither the sibling receipt nor even the selected new payload
    // can be read during publication. No unrelated bytes need to be copied.
    let sibling_guard = file_options(0).read(true).open(fixture.root.join(&sibling_receipt_key)).unwrap();
    let payload_guard = file_options(0).read(true).open(fixture.root.join(new_payload.key())).unwrap();
    let published = publish(parent.sha256(), candidate.sha256(), candidate.bytes()).unwrap();
    drop(payload_guard);
    drop(sibling_guard);
    let size = candidate.bytes().len() as u64;
    assert_eq!(published.key, format!("catalog/{}.parts", hex::encode(candidate.sha256())));
    assert_eq!(published.newly_published_index_bytes, size);
    fixture.remember_verified(leaf(candidate.sha256()), candidate.sha256(), size);
    assert_eq!(published.index.index().rows(), &[new, sibling]);
    assert_eq!(fixture.inventory().1, before.1 + size);
    assert!(fixture.inventory().1 <= 4096);
    assert_eq!(publish(parent.sha256(), candidate.sha256(), candidate.bytes()).unwrap()
        .newly_published_index_bytes, 0);
    assert_eq!(open_local_resource_partition_index(&fixture.root, NS, candidate.sha256()).unwrap()
        .bytes(), candidate.bytes());

    let load = |pin, expected: &[u8]| {
        let read = read_local_resource_partition_range(&fixture.root, NS, &hex::encode(pin),
            &hex::encode(A), "0", &expected.len().to_string(), "6").unwrap();
        assert_eq!(read.bytes.as_slice(), expected);
    };
    load(parent.sha256(), b"first");
    load(candidate.sha256(), b"first!");

    // Corrupt one byte in this fixture-owned incumbent: the original
    // identity and wrong bytes must survive the explicit retry unchanged.
    let candidate_path = leaf(candidate.sha256());
    let candidate_id = fixture.files.borrow()[&candidate_path];
    let mut conflicting = candidate.bytes().to_vec();
    *conflicting.last_mut().unwrap() ^= 1;
    {
        let mut file = file_options(0).read(true).write(true).open(&candidate_path).unwrap();
        assert_eq!(identify(&file, false).unwrap(), candidate_id);
        file.seek(SeekFrom::Start(size - 1)).unwrap();
        file.write_all(&conflicting[conflicting.len() - 1..]).unwrap();
    }
    let unchanged = fixture.inventory();
    assert!(publish(parent.sha256(), candidate.sha256(), candidate.bytes()).is_err());
    assert_eq!(verify(&candidate_path, candidate_id.volume,
        ShardObject { digest: Sha256::digest(&conflicting).into(), len: size }).unwrap(), candidate_id);
    assert_eq!(fixture.inventory(), unchanged);
    let parent_path = leaf(parent.sha256());
    let parent_id = fixture.files.borrow()[&parent_path];
    assert_eq!(verify(&parent_path, parent_id.volume, ShardObject {
        digest: parent.sha256(), len: parent.bytes().len() as u64
    }).unwrap(), parent_id);
    let installed = open_local_resource_partition_index(&fixture.root, NS, parent.sha256()).unwrap();
    assert_eq!(installed.bytes(), parent.bytes());
    assert_eq!(installed.index().rows(), &[old, sibling]);
}

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn partition_selection_rejects_stale_and_invalid_without_replacing_incumbent() {
    use crate::project_shards::pack::{encode_resource_partition_index, ResourcePartition};
    use crate::project_shards::pack::local::{LocalPartitionSelection, LocalPartitionSelectionVersion};
    use std::io::Read;

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_PARTITION_SELECTION_DIR");
    let (old, next, bad, sibling_key, new_payload) = {
        let mut writer = LocalPackStore::open(&fixture.root).unwrap();
        let mut child = |group, asset, bytes: &[u8]| {
            let fingerprint = [fp(asset, bytes)];
            let pack = writer.prepare(NS, &[PackGroup { id: group, assets: &fingerprint }],
                None, |_, _| Ok(Cursor::new(bytes))).unwrap();
            fixture.remember_snapshot(&pack);
            let receipt = writer.write_reuse_receipt(&pack.descriptor).unwrap();
            fixture.remember_receipt(&receipt);
            let payload = pack.descriptor.objects().next().unwrap();
            (ResourcePartition { id: group, first: asset, last: asset,
                receipt_sha256: receipt.sha256, root_sha256: pack.descriptor.root().digest() },
                receipt.key, payload)
        };
        let (old, _, _) = child(LEFT, A, b"first");
        let (next, _, new_payload) = child(LEFT, A, b"first!");
        let (sibling, sibling_key, _) = child(RIGHT, B, b"peer");
        let mut install = |rows: &[ResourcePartition]| {
            let index = encode_resource_partition_index(NS, rows).unwrap();
            let leaf = writer.files.metadata(index.bytes(), index.sha256(), "parts").unwrap();
            fixture.remember_verified(fixture.root.join(CATALOG).join(leaf), index.sha256(),
                index.bytes().len() as u64);
            index.sha256()
        };
        (install(&[old, sibling]), install(&[next, sibling]), install(&[next, ResourcePartition {
            receipt_sha256: [0x77; 32], ..sibling
        }]), sibling_key, new_payload)
    };
    let before = fixture.inventory();
    assert!(before.1 <= 4096);
    let mut reader = LocalPartitionSelection::open(&fixture.root, NS, old).unwrap();
    let initial = LocalPartitionSelectionVersion { generation: 0, index_sha256: old };
    let read = |reader: &LocalPartitionSelection, expected: &[u8]| {
        let range = reader.read_asset_range(A, 0, expected.len(), 6).unwrap();
        assert_eq!(range.bytes.as_slice(), expected);
    };
    let check_old = |reader: &LocalPartitionSelection| {
        assert_eq!(reader.version(), initial);
        read(reader, b"first");
    };
    check_old(&reader);
    let mut old_stream = reader.open_asset_stream(initial, A, 1, 4, 5).unwrap();
    assert_eq!(old_stream.verified_shard_bytes(), 5);
    assert!(reader.select_revision(LocalPartitionSelectionVersion { generation: 1, ..initial },
        LEFT, next).is_err());
    assert!(reader.select_revision(LocalPartitionSelectionVersion { index_sha256: next, ..initial },
        LEFT, next).is_err());
    assert!(reader.select_revision(initial, LEFT, [0x71; 32]).is_err());
    assert!(reader.select_revision(initial, LEFT, bad).is_err());
    check_old(&reader);

    let sibling_guard = file_options(0).read(true).open(fixture.root.join(sibling_key)).unwrap();
    let payload_guard = file_options(0).read(true).open(fixture.root.join(new_payload.key())).unwrap();
    let writer_guard = LocalPackStore::open(&fixture.root).unwrap();
    let mut verified_reader = LocalPartitionSelection::open(&fixture.root, NS, old).unwrap();
    assert!(verified_reader.select_verified_revision(initial, LEFT, next, A, 6).is_err());
    check_old(&verified_reader);
    let outside = verified_reader.select_verified_revision(initial, LEFT, next, B, 6).err().unwrap();
    assert_eq!(outside.to_string(), "resource selection witness is outside the selected partition");
    check_old(&verified_reader);
    let selected = reader.select_revision(initial, LEFT, next).unwrap();
    assert_eq!(selected, LocalPartitionSelectionVersion { generation: 1, index_sha256: next });
    let stale = reader.open_asset_stream(initial, A, 0, 6, 6).err().unwrap();
    assert_eq!(stale.to_string(), "stale local partition selection generation or pin");
    let budget = reader.open_asset_stream(selected, A, 0, 6, 5).err().unwrap();
    assert_eq!(budget.to_string(), "selected resource shard exceeds verification budget");
    drop(payload_guard);
    let budget = verified_reader.select_verified_revision(initial, LEFT, next, A, 5).err().unwrap();
    assert_eq!(budget.to_string(), "selected resource shard exceeds verification budget");
    check_old(&verified_reader);
    let (verified, mut witness) =
        verified_reader.select_verified_revision(initial, LEFT, next, A, 6).unwrap();
    assert_eq!(verified, selected);
    assert_eq!(verified_reader.version(), selected);
    assert_eq!(witness.verified_shard_bytes(), 6);
    let mut first_byte = [0; 1];
    witness.read_exact(&mut first_byte).unwrap();
    assert_eq!(&first_byte, b"f");
    assert_eq!(witness.remaining(), 0);
    drop(witness);
    drop(verified_reader);
    for (pin, partition, offset, length) in [
        (hex::encode(bad), hex::encode(LEFT), "4", "2"),
        (hex::encode(next), hex::encode(RIGHT), "4", "2"),
        (hex::encode(next), hex::encode(LEFT), "4", "0"),
        (hex::encode(next), hex::encode(LEFT), "5", "2"),
    ] {
        assert!(super::super::open_local_resource_partition_revision_range(
            &fixture.root, NS, &hex::encode(old), &pin, &partition, &hex::encode(A),
            offset, length, "6",
        ).is_err());
    }
    let mut revision_stream = super::super::open_local_resource_partition_revision_range(
        &fixture.root, NS, &hex::encode(old), &hex::encode(next), &hex::encode(LEFT),
        &hex::encode(A), "4", "2", "6",
    ).unwrap();
    let mut tail = [0; 2];
    revision_stream.read_exact(&mut tail).unwrap();
    assert_eq!(&tail, b"t!");
    assert_eq!(revision_stream.remaining(), 0);
    drop(revision_stream);
    let mut next_stream = reader.open_asset_stream(selected, A, 0, 6, 6).unwrap();
    assert_eq!(next_stream.verified_shard_bytes(), 6);
    let mut old_bytes = [0; 4];
    old_stream.read_exact(&mut old_bytes).unwrap();
    assert_eq!(&old_bytes, b"irst");
    assert_eq!(old_stream.remaining(), 0);
    let mut next_bytes = [0; 6];
    next_stream.read_exact(&mut next_bytes[..2]).unwrap();
    next_stream.read_exact(&mut next_bytes[2..]).unwrap();
    assert_eq!(&next_bytes, b"first!");
    assert_eq!(reader.version(), selected);
    drop(next_stream);
    drop(old_stream);
    drop(writer_guard);
    drop(sibling_guard);
    read(&reader, b"first!");
    assert!(reader.select_revision(initial, LEFT, old).is_err());
    assert_eq!(reader.version(), selected);
    read(&reader, b"first!");
    read(&LocalPartitionSelection::open(&fixture.root, NS, old).unwrap(), b"first");
    assert_eq!(fixture.inventory(), before);

    assert!(reader.persist_checkpoint(initial).is_err());
    let old_reader = LocalPartitionSelection::open(&fixture.root, NS, old).unwrap();
    let mut pins = Vec::new();
    for (active, version) in [(&old_reader, initial), (&reader, selected)] {
        let expected = active.export_receipt().unwrap();
        let pin = active.persist_checkpoint(version).unwrap();
        fixture.remember_verified(fixture.root.join(CATALOG)
            .join(format!("{}.selection", hex::encode(pin))), pin, expected.bytes().len() as u64);
        assert_eq!(expected.sha256(), pin);
        assert_eq!(active.persist_checkpoint(version).unwrap(), pin);
        let reopened = LocalPartitionSelection::reopen_persisted_checkpoint(&fixture.root, NS, pin).unwrap();
        assert_eq!(reopened.version(), version);
        read(&reopened, if version == initial { b"first" } else { b"first!" });
        let before_read = fixture.inventory();
        let pin_hex = hex::encode(pin);
        let asset_hex = hex::encode(A);
        let checkpoint_read = |namespace: &str, pin: &str, offset: &str, length: &str, budget: &str| {
            super::super::read_local_resource_partition_checkpoint_range(
                &fixture.root, namespace, pin, &asset_hex, offset, length, budget,
            )
        };
        let expected = if version == initial { b"st" } else { b"t!" };
        let offset = if version == initial { "3" } else { "4" };
        let fetched = checkpoint_read(NS, &pin_hex, offset, "2", "6").unwrap();
        assert_eq!(fetched.bytes.as_slice(), expected);
        assert_eq!(fetched.verified_shard_bytes, if version == initial { 5 } else { 6 });
        assert!(checkpoint_read(NS, &pin_hex, offset, "2", "4").is_err());
        assert!(checkpoint_read("wrong.scope", &pin_hex, offset, "2", "6").is_err());
        assert!(checkpoint_read(NS, &hex::encode([0xa0; 32]), offset, "2", "6").is_err());
        let oversized = super::super::read_local_resource_partition_checkpoint_range(
            Path::new(""), NS, &pin_hex, &asset_hex, "0", "1048577", "6",
        ).err().unwrap();
        assert_eq!(oversized.to_string(), "invalid bounded resource output range");
        assert_eq!(fixture.inventory(), before_read);
        pins.push(pin);
    }
    assert_ne!(pins[0], pins[1]);
    assert!(LocalPartitionSelection::reopen_persisted_checkpoint(&fixture.root, "wrong.scope", pins[1]).is_err());
}


#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn pinned_chunk_index_installs_reuses_and_reads_one_small_tail_without_fallback() {
    use crate::project_shards::pack::chunks::{persisted::chunk_index_storage_bytes, ChunkReadLimits, CHUNK_BYTES};
    use std::io::{Read, Seek, SeekFrom, Write};

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_CHUNK_INDEX_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let mut input = vec![9; CHUNK_BYTES];
    input.extend_from_slice(b"end");
    let assets = [fp(A, &input)];
    let groups = [PackGroup { id: LEFT, assets: &assets }];
    let mut writer = LocalPackStore::open(&fixture.root).unwrap();
    let snapshot = writer.prepare(NS, &groups, None, |group, asset| {
        assert_eq!((group, asset), (LEFT, A));
        Ok(Cursor::new(input.as_slice()))
    }).unwrap();
    fixture.remember_snapshot(&snapshot);
    let receipt = writer.write_reuse_receipt(&snapshot.descriptor).unwrap();
    fixture.remember_receipt(&receipt);
    let receipt_file = fixture.root.join(&receipt.key);
    let original_receipt = fs::read(&receipt_file).unwrap();
    let object = snapshot.descriptor.objects().next().unwrap();
    let object_path = fixture.root.join(object.key());
    let limit = LocalChunkIndexBuildLimits {
        shard_bytes: object.len, index_bytes: chunk_index_storage_bytes(object).unwrap(),
    };
    let prior = fixture.inventory();
    assert!(writer.install_chunk_index(NS, receipt.sha256, object,
        LocalChunkIndexBuildLimits { index_bytes: limit.index_bytes - 1, ..limit }).is_err());
    assert!(writer.install_chunk_index(NS, receipt.sha256, object,
        LocalChunkIndexBuildLimits { shard_bytes: limit.shard_bytes - 1, ..limit }).is_err());
    assert!(writer.install_chunk_index(NS, [0xff; 32], object, limit).is_err());
    assert!(writer.install_chunk_index(NS, receipt.sha256, ShardObject { digest: [0xff; 32], ..object }, limit).is_err());
    assert_eq!(fixture.inventory(), prior);

    let installed = writer.install_chunk_index(NS, receipt.sha256, object, limit).unwrap();
    let sidecar = fixture.root.join(&installed.key);
    fixture.remember_verified(sidecar.clone(), installed.sha256, installed.stored_bytes);
    let outcome = (installed.stored_bytes, installed.newly_added_bytes, installed.peak_owned_stage_bytes);
    assert_eq!(outcome, (limit.index_bytes, limit.index_bytes, limit.index_bytes));
    let incumbent = fixture.files.borrow()[&sidecar];
    let after_install = fixture.inventory();
    let again = writer.install_chunk_index(NS, receipt.sha256, object, limit).unwrap();
    assert_eq!((again.pin, again.key, again.sha256, again.newly_added_bytes),
        (installed.pin, installed.key.clone(), installed.sha256, 0));
    assert_eq!(verify(&sidecar, incumbent.volume, ShardObject { len: installed.stored_bytes, digest: installed.sha256 }).unwrap(),
        incumbent);
    assert_eq!(fixture.inventory(), after_install);

    // The original writer remains held. A 3-byte budget cannot verify the
    // full shard but can authenticate its 3-byte tail with one proof record.
    let reader = LocalResourceReader::open(&fixture.root, NS, receipt.sha256).unwrap();
    let start = CHUNK_BYTES as u64;
    let read_limit = ChunkReadLimits { payload_bytes: 3, proof_bytes: 32 };
    assert!(reader.read_asset_range(A, start, 3, 3).is_err());
    let range = reader.read_asset_range_with_chunk_index(A, start, 3, installed.pin, read_limit).unwrap();
    assert_eq!((range.bytes.as_slice(), range.verified_payload_bytes, range.verified_proof_bytes), (b"end".as_slice(), 3, 32));
    assert!(reader.read_asset_range_with_chunk_index(A, start, 0, installed.pin, read_limit).is_err());
    assert!(reader.read_asset_range_with_chunk_index(A, start, 3, installed.pin,
        ChunkReadLimits { payload_bytes: 2, ..read_limit }).is_err());
    assert!(reader.read_asset_range_with_chunk_index(A, start, 3, installed.pin,
        ChunkReadLimits { proof_bytes: 31, ..read_limit }).is_err());
    let mut wrong = installed.pin;
    wrong.shard.digest[0] ^= 1;
    assert!(reader.read_asset_range_with_chunk_index(A, start, 3, wrong, read_limit).is_err());
    wrong = installed.pin;
    wrong.root[0] ^= 1;
    assert!(reader.read_asset_range_with_chunk_index(A, start, 3, wrong, read_limit).is_err());

    // Mutate only the owned first proof record (leaf 0, sibling of the tail)
    // while keeping the canonical header and exact file identity/length.
    let mut file = file_options(0).read(true).write(true).open(&sidecar).unwrap();
    assert_eq!(identify(&file, false).unwrap(), incumbent);
    let proof_at = installed.stored_bytes - 3 * 32; // 2 leaves and their parent
    file.seek(SeekFrom::Start(proof_at)).unwrap();
    let mut byte = [0];
    file.read_exact(&mut byte).unwrap();
    file.seek(SeekFrom::Start(proof_at)).unwrap();
    byte[0] ^= 1;
    file.write_all(&byte).unwrap();
    file.flush().unwrap();
    drop(file);
    let tampered = fs::read(&sidecar).unwrap();
    let full_budget = ChunkReadLimits { payload_bytes: object.len, ..read_limit };
    assert!(reader.read_asset_range_with_chunk_index(A, start, 3, installed.pin, full_budget).is_err(),
        "corruption cannot silently fall back even with a full-shard budget");
    assert_eq!(reader.read_asset_range(A, start, 3, object.len).unwrap().bytes.as_slice(), b"end");
    assert!(writer.install_chunk_index(NS, receipt.sha256, object, limit).is_err());
    assert_eq!(fs::read(&sidecar).unwrap(), tampered);
    assert_eq!(fs::read(&receipt_file).unwrap(), original_receipt);
    assert_eq!(fs::read(&object_path).unwrap(), input);
    assert_eq!(fixture.inventory(), after_install);
    drop(reader);
    drop(writer);
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned residue remains");
}

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn pinned_chunk_partition_and_checkpoint_read_selected_asset_without_sibling() {
    use crate::project_shards::pack::{encode_resource_partition_index, ResourcePartition,
        chunks::{persisted::chunk_index_storage_bytes, ChunkReadLimits, CHUNK_BYTES}};

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_CHUNK_PARTITION_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let mut input = vec![9; CHUNK_BYTES];
    input.extend_from_slice(b"end");
    let assets = [fp(A, &input)];
    let mut writer = LocalPackStore::open(&fixture.root).unwrap();
    let pack = writer.prepare(NS, &[PackGroup { id: LEFT, assets: &assets }], None, |group, id| {
        assert_eq!((group, id), (LEFT, A));
        Ok(Cursor::new(input.as_slice()))
    }).unwrap();
    fixture.remember_snapshot(&pack);
    let receipt = writer.write_reuse_receipt(&pack.descriptor).unwrap();
    fixture.remember_receipt(&receipt);
    let shard = pack.descriptor.objects().next().unwrap();
    let installed = writer.install_chunk_index(NS, receipt.sha256, shard, LocalChunkIndexBuildLimits {
        shard_bytes: shard.len, index_bytes: chunk_index_storage_bytes(shard).unwrap(),
    }).unwrap();
    fixture.remember_verified(fixture.root.join(&installed.key), installed.sha256, installed.stored_bytes);

    let selected = ResourcePartition { id: LEFT, first: A, last: A, receipt_sha256: receipt.sha256,
        root_sha256: pack.descriptor.root().digest() };
    let absent = ResourcePartition { id: RIGHT, first: B, last: B, receipt_sha256: [0x35; 32],
        root_sha256: [0x36; 32] };
    let encoded = encode_resource_partition_index(NS, &[selected, absent]).unwrap();
    let index_pin = encoded.sha256();
    let leaf = writer.files.metadata(encoded.bytes(), index_pin, "parts").unwrap();
    fixture.remember_verified(fixture.root.join(CATALOG).join(leaf), index_pin, encoded.bytes().len() as u64);
    drop(writer); // explicit checkpoint publication takes its own writer lease

    let selected = LocalPartitionSelection::open(&fixture.root, NS, index_pin).unwrap();
    let version = selected.version();
    let checkpoint = selected.export_receipt().unwrap();
    let persisted = selected.persist_checkpoint(version).unwrap();
    assert_eq!(persisted, checkpoint.sha256());
    fixture.remember_verified(fixture.root.join(CATALOG).join(format!("{}.selection", hex::encode(persisted))),
        persisted, checkpoint.bytes().len() as u64);
    let missing = fixture.root.join(CATALOG).join(format!("{}.receipt", hex::encode(absent.receipt_sha256)));
    assert!(!missing.exists(), "test requires an absent sibling receipt");
    let writer = LocalPackStore::open(&fixture.root).unwrap();
    let before = fixture.inventory();
    let index_pin = hex::encode(index_pin);
    let checkpoint_pin = hex::encode(persisted);
    let asset = hex::encode(A);
    let offset = CHUNK_BYTES.to_string();
    let chunk = format!("{}:{}:{}", hex::encode(shard.digest), shard.len, hex::encode(installed.pin.root));
    let wrong_root = format!("{}:{}:{}", hex::encode(shard.digest), shard.len, hex::encode([0xff; 32]));
    let missing_pin = hex::encode([0xfe; 32]);
    let read = |source, request_asset: &str, pin: &str, payload: &str, proof: &str| {
        read_local_resource_partition_range_with_chunk_index(&fixture.root, NS, source, request_asset,
            &offset, "3", payload, pin, proof)
    };
    for source in [
        LocalChunkPartitionReadPin::Index(&index_pin), LocalChunkPartitionReadPin::Checkpoint(&checkpoint_pin),
    ] {
        let range = read(source, &asset, &chunk, "3", "32").unwrap();
        assert_eq!((range.bytes.as_slice(), range.verified_payload_bytes, range.verified_proof_bytes),
            (b"end".as_slice(), 3, 32));
        for (pin, payload, proof) in [
            ("bad", "3", "32"), (wrong_root.as_str(), "65539", "32"),
            (chunk.as_str(), "2", "32"), (chunk.as_str(), "3", "31"),
            (chunk.as_str(), "3", "032"),
        ] {
            assert!(read(source, &asset, pin, payload, proof).is_err(), "bad input yielded data");
        }
        assert!(read(source, &hex::encode(B), &chunk, "65539", "32").is_err());
    }
    for source in [
        LocalChunkPartitionReadPin::Index(&missing_pin), LocalChunkPartitionReadPin::Checkpoint(&missing_pin),
    ] {
        assert!(read(source, &asset, &chunk, "3", "32").is_err());
    }
    let stale = LocalPartitionSelectionVersion { generation: version.generation + 1, ..version };
    assert!(selected.read_asset_range_with_chunk_index(stale, A, CHUNK_BYTES as u64, 3, installed.pin,
        ChunkReadLimits { payload_bytes: 3, proof_bytes: 32 }).is_err());
    assert_eq!(selected.version(), version);
    assert!(!missing.exists());
    assert_eq!(fixture.inventory(), before);
    drop(selected);
    drop(writer);
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned residue remains");
}


#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn ordinary_striped_asset_crosses_two_files_and_reuses_only_the_unchanged_peer() {
    use crate::project_shards::pack::chunks::{persisted::chunk_index_leaf, ChunkReadLimits, CHUNK_BYTES};
    use crate::project_shards::pack::striped::MAX_RECEIPT_BYTES;

    let fixture = Fixture::open_with("WANG_TEST_RESOURCE_STRIPED_ASSET_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let source_dir = parent.join("striped-source");
    fs::create_dir(&source_dir).unwrap();
    let source_id = HeldDir::open(source_dir.clone()).unwrap().id;
    let mut first = vec![b'x'; CHUNK_BYTES];
    first.extend_from_slice(b"ab");
    let peer = b"peer";
    let mut input = first.clone();
    input.extend_from_slice(peer);
    let source = OwnedSource::create(&source_dir, "asset.bin", &input);
    let object = |data: &[u8]| ShardObject { len: data.len() as u64, digest: Sha256::digest(data).into() };
    let limits = LocalStripedAssetLimits {
        source_bytes: 128 * 1024, stage_bytes: 128 * 1024, publication_bytes: 256 * 1024,
    };
    let old_plan = [object(&first), object(peer)];
    let dry = fixture.inventory();
    let ceiling = LocalStripedAssetLimits { stage_bytes: first.len() as u64 - 1, ..limits };
    assert!(prepare_local_striped_asset(&source_dir, "asset.bin", &fixture.root, NS, A,
        &old_plan, None, ceiling).is_err());
    assert_eq!(fixture.inventory(), dry);
    let ceiling = LocalStripedAssetLimits { publication_bytes: input.len() as u64, ..limits };
    assert!(prepare_local_striped_asset(&source_dir, "asset.bin", &fixture.root, NS, A,
        &old_plan, None, ceiling).is_err());
    assert_eq!(fixture.inventory(), dry);

    let remember = |installed: &LocalStripedAssetInstall| {
        use crate::project_shards::pack::{chunks::persisted::chunk_index_storage_bytes, striped::decode};
        let path = fixture.root.join(&installed.receipt_key);
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.len() <= MAX_RECEIPT_BYTES);
        fixture.remember_verified(path, installed.receipt_sha256, installed.receipt_bytes);
        let receipt = decode(NS, A, installed.receipt_sha256, &bytes).unwrap();
        for row in &receipt.rows {
            let shard = row.pin.shard;
            fixture.remember_verified(fixture.root.join(shard.key()), shard.digest, shard.len);
            let sidecar = fixture.root.join(CATALOG).join(chunk_index_leaf(row.pin));
            fixture.remember_verified(sidecar, row.sidecar_sha256, chunk_index_storage_bytes(shard).unwrap());
        }
        receipt
    };

    let old = prepare_local_striped_asset(&source_dir, "asset.bin", &fixture.root, NS, A,
        &old_plan, None, limits).unwrap();
    let old_receipt = remember(&old);
    let old_shard_path = fixture.root.join(old_plan[0].key());
    let old_receipt_path = fixture.root.join(&old.receipt_key);
    let old_receipt_bytes = fs::read(&old_receipt_path).unwrap();
    let peer_shard_path = fixture.root.join(old_plan[1].key());
    let peer_index_path = fixture.root.join(CATALOG).join(chunk_index_leaf(old_receipt.rows[1].pin));
    let peer_shard_id = fixture.files.borrow()[&peer_shard_path];
    let peer_index_id = fixture.files.borrow()[&peer_index_path];
    let peer_index_bytes = fs::read(&peer_index_path).unwrap();
    let initial = LocalStripedAssetReader::open(&fixture.root, NS, A, old.receipt_sha256).unwrap();
    let old_limits = ChunkReadLimits { payload_bytes: 6, proof_bytes: 32 };
    let old_range = initial.read_range(CHUNK_BYTES as u64, 4, old_limits).unwrap();
    assert_eq!((old_range.bytes.as_slice(), old_range.verified_payload_bytes, old_range.verified_proof_bytes),
        (b"abpe".as_slice(), 6, 32));

    first.push(b'!');
    let mut next_input = first.clone();
    next_input.extend_from_slice(peer);
    source.replace_bytes(&next_input);
    let planned = [object(&first), object(peer)];
    let newer = prepare_local_striped_asset(&source_dir, "asset.bin", &fixture.root, NS, A,
        &planned, Some(old.receipt_sha256), limits).unwrap();
    let new_receipt = remember(&newer);
    assert_ne!(newer.receipt_sha256, old.receipt_sha256);
    assert_eq!(newer.reused_stripes, 1);
    assert_eq!(newer.new_shard_bytes, first.len() as u64);
    assert!(newer.new_sidecar_bytes > 0 && newer.new_receipt_bytes > 0);
    assert!(newer.peak_owned_stage_bytes <= limits.stage_bytes);
    assert_eq!(new_receipt.rows[1], old_receipt.rows[1]);
    assert_eq!(fixture.files.borrow()[&peer_shard_path], peer_shard_id);
    assert_eq!(fixture.files.borrow()[&peer_index_path], peer_index_id);
    assert_eq!(fs::read(&old_receipt_path).unwrap(), old_receipt_bytes);
    assert_eq!(fs::read(&old_shard_path).unwrap().as_slice(), &input[..CHUNK_BYTES + 2]);
    assert_eq!(fs::read(&peer_index_path).unwrap(), peer_index_bytes);

    let newer_reader = LocalStripedAssetReader::open(&fixture.root, NS, A, newer.receipt_sha256).unwrap();
    let new_cost = ChunkReadLimits { payload_bytes: 7, proof_bytes: 32 };
    // Lock the first sidecar as well as the second payload. Both short
    // budgets must refuse before even opening the first sidecar.
    let first_index = fixture.root.join(CATALOG).join(chunk_index_leaf(new_receipt.rows[0].pin));
    let held_first = file_options(0).read(true).open(&first_index).unwrap();
    let held_peer = file_options(0).read(true).open(&peer_shard_path).unwrap();
    for cap in [ChunkReadLimits { payload_bytes: 6, ..new_cost }, ChunkReadLimits { proof_bytes: 31, ..new_cost }] {
        let error = newer_reader.read_range(CHUNK_BYTES as u64 + 1, 4, cap).unwrap_err();
        assert_eq!(error.to_string(), "striped range exceeds an aggregate verification budget");
    }
    drop(held_first);
    let error = newer_reader.read_range(CHUNK_BYTES as u64 + 1, 4, new_cost).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION as i32));
    drop(held_peer);
    assert_eq!(newer_reader.read_range(CHUNK_BYTES as u64 + 1, 4, new_cost).unwrap().bytes.as_slice(), b"b!pe");
    assert_eq!(initial.read_range(CHUNK_BYTES as u64, 4, old_limits).unwrap().bytes.as_slice(), b"abpe");
    assert!(LocalStripedAssetReader::open(&fixture.root, NS, A, [0xf0; 32]).is_err());
    assert!(LocalStripedAssetReader::open(&fixture.root, NS, B, old.receipt_sha256).is_err());

    // Change the second physical stripe in place without touching its pin or
    // length: the complete cross-stripe call now refuses even the old prefix.
    let mut file = file_options(0).read(true).write(true).open(&peer_shard_path).unwrap();
    assert_eq!(identify(&file, false).unwrap(), peer_shard_id);
    file.write_all(b"Xeer").unwrap();
    file.flush().unwrap();
    drop(file);
    let error = newer_reader.read_range(CHUNK_BYTES as u64 + 1, 4, new_cost).unwrap_err();
    assert_eq!(error.to_string(), "chunk bytes or proof did not match the independent pin");
    // The first stripe still independently verifies; the failed combined
    // result above did not make a partial Vec available to its caller.
    assert_eq!(newer_reader.read_range(CHUNK_BYTES as u64 + 1, 2,
        ChunkReadLimits { payload_bytes: 3, proof_bytes: 32 }).unwrap().bytes.as_slice(), b"b!");
    assert_eq!(fs::read(&old_receipt_path).unwrap(), old_receipt_bytes);
    assert!(fixture.inventory().1 <= CAP);

    drop(newer_reader);
    drop(initial);
    drop(source);
    assert_eq!(HeldDir::open(source_dir.clone()).unwrap().id, source_id);
    fs::remove_dir(&source_dir).unwrap();
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned striped residue remains");
}
