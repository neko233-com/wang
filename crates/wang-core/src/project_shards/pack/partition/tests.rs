use super::*;
use crate::project_shards::pack::{
    encode_reuse_receipt, finish, AssetFingerprint, GroupRecord, PackStats, ShardObject,
};
use std::cell::Cell;

const NS: &str = "studio.game";

fn id(n: u16) -> AssetId {
    let mut id = [0; 16];
    id[14..].copy_from_slice(&n.to_be_bytes());
    id
}

fn child(namespace: &str, start: u16, count: u16, first_len: u64) -> PackDescriptor {
    let groups = (0..count).map(|i| {
        let key = id(start + i);
        let len = if i == 0 { first_len } else { 1 };
        GroupRecord {
            id: key,
            assets: vec![AssetFingerprint { id: key, len, digest: [0x11; 32] }],
            object: ShardObject { len, digest: [0x22; 32] },
        }
    }).collect();
    finish(namespace, groups, PackStats::default()).unwrap().descriptor
}

fn row(part: u8, first: u16, last: u16, child: &PackDescriptor) -> ResourcePartition {
    ResourcePartition { id: [part; 16], first: id(first), last: id(last),
        receipt_sha256: encode_reuse_receipt(child).sha256(), root_sha256: child.root().digest() }
}

#[test]
fn partition_index_admits_257_virtual_groups_and_only_opens_selected_child() {
    let early = child(NS, 1, 129, 2u64 << 40);
    let late = child(NS, 240, 128, 6);
    assert_eq!(early.objects().len() + late.objects().len(), 257);
    let rows = [row(1, 0, 199, &early), row(2, 230, 400, &late)];
    let wire = encode_resource_partition_index(NS, &rows).unwrap();
    let index = ResourcePartitionIndex::open(NS, wire.sha256(), wire.bytes()).unwrap();
    assert_eq!(index.rows(), rows);
    assert_eq!(encode_resource_partition_index(NS, index.rows()).unwrap().bytes(), wire.bytes());
    assert_eq!(index.route(id(0)), Some(&rows[0]));
    assert_eq!(index.route(id(400)), Some(&rows[1]));
    let opened = Cell::new(0);
    let selected = encode_reuse_receipt(&late);
    let loaded = index.with_selected(id(240), |row| {
        opened.set(opened.get() + 1);
        assert_eq!(row.id, [2; 16]);
        index.open_child_receipt(id(240), selected.bytes())
    }).unwrap();
    assert_eq!(loaded.objects().len(), 128);
    assert!(index.with_selected(id(211), |_| -> io::Result<()> { panic!("hole must not open a child") }).is_err());
    assert!(index.with_selected(id(450), |_| -> io::Result<()> { panic!("out-of-range must not open a child") }).is_err());
    assert!(index.with_selected(id(240), |row| -> io::Result<()> {
        assert_eq!(row.id, [2; 16]);
        opened.set(opened.get() + 1);
        Err(io::Error::from(io::ErrorKind::NotFound))
    }).is_err());
    assert_eq!(opened.get(), 2);
}

#[test]
fn partition_index_refuses_overlap_wrong_pins_and_child_outside_reserved_range() {
    let a = child(NS, 9, 2, 5);
    let b = child(NS, 30, 2, 6);
    let rows = [row(1, 7, 19, &a), row(2, 22, 39, &b)];
    let good = encode_resource_partition_index(NS, &rows).unwrap();
    assert!(ResourcePartitionIndex::open("studio.other", good.sha256(), good.bytes()).is_err());
    assert!(ResourcePartitionIndex::open(NS, [0; 32], good.bytes()).is_err());
    let mut trailing = good.bytes().to_vec();
    trailing.push(0);
    let digest = Sha256::digest(&trailing).into();
    assert!(ResourcePartitionIndex::open(NS, digest, &trailing).is_err());

    let mut overlap = rows;
    overlap[1].first = overlap[0].last;
    assert!(encode_resource_partition_index(NS, &overlap).is_err());
    let mut duplicate = rows;
    duplicate[1].id = duplicate[0].id;
    assert!(encode_resource_partition_index(NS, &duplicate).is_err());
    let mut malformed = good.bytes().to_vec();
    let second = MAGIC.len() + 1 + NS.len() + 2 + ROW_BYTES;
    malformed[second..second + 16].copy_from_slice(&rows[0].last);
    assert!(ResourcePartitionIndex::open(NS, Sha256::digest(&malformed).into(), &malformed).is_err());
    malformed.copy_from_slice(good.bytes());
    malformed[second + 32..second + 48].copy_from_slice(&rows[0].id);
    assert!(ResourcePartitionIndex::open(NS, Sha256::digest(&malformed).into(), &malformed).is_err());

    let bytes = encode_reuse_receipt(&a);
    let other_bytes = encode_reuse_receipt(&b);
    let index = ResourcePartitionIndex::open(NS, good.sha256(), good.bytes()).unwrap();
    assert!(index.open_child_receipt(id(9), other_bytes.bytes()).is_err());
    assert!(index.open_child_receipt(id(9), bytes.bytes()).is_ok());
    let wrong_namespace = child("studio.other", 9, 2, 5);
    let empty = child(NS, 9, 0, 5);
    for denied in [
        ResourcePartition { root_sha256: rows[1].root_sha256, ..rows[0] },
        ResourcePartition { last: id(9), ..rows[0] },
        row(1, 7, 19, &wrong_namespace),
        row(1, 7, 19, &empty),
    ] {
        let wire = encode_resource_partition_index(NS, &[denied, rows[1]]).unwrap();
        let index = ResourcePartitionIndex::open(NS, wire.sha256(), wire.bytes()).unwrap();
        let raw = if denied.receipt_sha256 == bytes.sha256() { encode_reuse_receipt(&a) }
            else if denied.receipt_sha256 == encode_reuse_receipt(&empty).sha256() { encode_reuse_receipt(&empty) }
            else { encode_reuse_receipt(&wrong_namespace) };
        assert!(index.open_child_receipt(id(9), raw.bytes()).is_err());
    }
}

#[test]
fn partition_index_caps_rows_before_decode_and_never_reorders() {
    let a = child(NS, 1, 1, 1);
    let mut rows: Vec<_> = (0..MAX_RESOURCE_PARTITIONS as u16).map(|i| {
        ResourcePartition { id: id(i), ..row(1, i, i, &a) }
    }).collect();
    let wire = encode_resource_partition_index(NS, &rows).unwrap();
    let index = ResourcePartitionIndex::open(NS, wire.sha256(), wire.bytes()).unwrap();
    assert_eq!(index.rows().len(), MAX_RESOURCE_PARTITIONS);
    rows.swap(0, 1);
    assert!(encode_resource_partition_index(NS, &rows).is_err());
    rows.swap(0, 1);
    rows.push(ResourcePartition { id: id(256), ..row(1, 256, 256, &a) });
    assert!(encode_resource_partition_index(NS, &rows).is_err());
    let mut bad_count = wire.bytes().to_vec();
    let field = MAGIC.len() + 1 + NS.len();
    bad_count[field..field + 2].copy_from_slice(&257u16.to_le_bytes());
    assert!(ResourcePartitionIndex::open(NS, Sha256::digest(&bad_count).into(), &bad_count).is_err());
}
