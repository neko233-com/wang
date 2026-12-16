use super::*;
use crate::project_shards::pack::{prepare_pack, AssetId, GroupId, PackStore};
use std::{collections::BTreeMap, io::Cursor};

const NS: &str = "studio.game";
const LEFT: GroupId = [11; 16];
const RIGHT: GroupId = [22; 16];
const A: AssetId = [1; 16];
const B: AssetId = [2; 16];
const C: AssetId = [3; 16];

#[derive(Default)]
struct TestStore {
    objects: BTreeMap<[u8; 32], Vec<u8>>,
    confirmed: Vec<ShardObject>,
    stages: usize,
}

impl PackStore for TestStore {
    type Stage = Vec<u8>;

    fn begin_shard(&mut self) -> io::Result<Vec<u8>> {
        self.stages += 1;
        Ok(Vec::new())
    }

    fn seal_shard(&mut self, stage: Vec<u8>, object: ShardObject) -> io::Result<()> {
        assert_eq!(object.len, stage.len() as u64);
        assert_eq!(object.digest, <[u8; 32]>::from(Sha256::digest(&stage)));
        let value = self.objects.entry(object.digest).or_insert_with(|| stage.clone());
        assert_eq!(&*value, &stage);
        Ok(())
    }

    fn confirm_retained(&mut self, object: ShardObject) -> io::Result<()> {
        self.confirmed.push(object);
        let bytes = self.objects.get(&object.digest).ok_or(io::ErrorKind::NotFound)?;
        if object.len != bytes.len() as u64 || object.digest != <[u8; 32]>::from(Sha256::digest(bytes)) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }
}

fn fp(id: AssetId, data: &[u8]) -> AssetFingerprint {
    AssetFingerprint { id, len: data.len() as u64, digest: Sha256::digest(data).into() }
}

fn plan<'a>(left: &'a [AssetFingerprint], right: &'a [AssetFingerprint]) -> [PackGroup<'a>; 2] {
    [PackGroup { id: LEFT, assets: left }, PackGroup { id: RIGHT, assets: right }]
}

fn baseline(store: &mut TestStore) -> PackDescriptor {
    let left = [fp(A, b"a"), fp(B, b"bb")];
    let right = [fp(C, b"ccc")];
    prepare_pack(NS, &plan(&left, &right), None, store, |group, id| {
        Ok(Cursor::new(match (group, id) {
            (LEFT, A) => b"a".as_slice(), (LEFT, B) => b"bb".as_slice(),
            (RIGHT, C) => b"ccc".as_slice(), _ => panic!("not on the plan"),
        }))
    }).unwrap().descriptor
}

#[test]
fn exact_v2_receipt_rebuilds_reusable_descriptor_and_requires_retained_bytes() {
    let mut store = TestStore::default();
    let initial = baseline(&mut store);
    let receipt = encode_reuse_receipt(&initial);
    let pinned = receipt.sha256();
    assert!(receipt.bytes().len() < 512);
    let bytes = receipt.bytes().to_vec();
    let old_digest = initial.digest();
    let old_root = initial.root().digest();
    let old_pages: Vec<_> = initial.pages().iter().map(|page| page.digest()).collect();
    let old_objects: Vec<_> = initial.objects().collect();
    drop(initial);
    let prior = open_reuse_receipt(NS, pinned, &bytes).unwrap();
    assert_eq!(prior.digest(), old_digest);
    assert_eq!(prior.root().digest(), old_root);
    assert_eq!(prior.pages().iter().map(|page| page.digest()).collect::<Vec<_>>(), old_pages);
    assert_eq!(prior.objects().collect::<Vec<_>>(), old_objects);
    let reencoded = encode_reuse_receipt(&prior);
    assert_eq!(reencoded.bytes(), bytes);
    assert_eq!(reencoded.sha256(), pinned);

    let left = [fp(A, b"aa"), fp(B, b"bb")];
    let right = [fp(C, b"ccc")];
    let mut opened = Vec::new();
    let update = prepare_pack(NS, &plan(&left, &right), Some(&prior), &mut store, |group, id| {
        opened.push((group, id));
        Ok(Cursor::new(match (group, id) {
            (LEFT, A) => b"aa".as_slice(),
            (LEFT, B) => b"bb".as_slice(),
            _ => panic!("prior receipt must keep the right source unopened"),
        }))
    }).unwrap();
    assert_eq!(opened, [(LEFT, A), (LEFT, B)]);
    assert_eq!(store.confirmed, [old_objects[1]]);
    assert_eq!(update.descriptor.objects().nth(1), Some(old_objects[1]));
    assert_eq!(update.stats.reused_shards, 1);
    assert_eq!(update.stats.changed_shard_bytes, 4);

    // Receipt admission involves no trusted object I/O. A corrupt retained
    // object must still fail store confirmation before any staging begins.
    store.objects.get_mut(&old_objects[1].digest).unwrap()[0] ^= 1;
    let stages = store.stages;
    assert_eq!(prepare_pack(NS, &plan(&left, &right), Some(&prior), &mut store, |_, _| -> io::Result<Cursor<&[u8]>> {
        panic!("bad retained custody must not reopen inputs")
    }).unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(stages, store.stages);
}

#[test]
fn v2_receipt_refuses_unpinned_and_noncanonical_metadata() {
    let receipt = encode_reuse_receipt(&baseline(&mut TestStore::default()));
    let bytes = receipt.bytes();
    assert!(open_reuse_receipt(NS, [0; 32], bytes).is_err());
    assert!(open_reuse_receipt("studio.other", receipt.sha256(), bytes).is_err());
    let derived = MAGIC.len() + 1 + NS.len();
    let count = derived + 64;
    let first = count + 2;
    let rows = first + GROUP_BYTES;
    let second = rows + 2 * ASSET_BYTES;
    let refuse_even_if_repinned = |bad: &[u8]| {
        assert_eq!(open_reuse_receipt(NS, Sha256::digest(bad).into(), bad)
            .unwrap_err().kind(), io::ErrorKind::InvalidData);
    };
    refuse_even_if_repinned(b"WANG.resource.local\0\x01");
    for end in [MAGIC.len(), count + 1, first + GROUP_BYTES - 1, bytes.len() - 1] {
        refuse_even_if_repinned(&bytes[..end]);
    }
    let mut extra = bytes.to_vec();
    extra.push(0);
    refuse_even_if_repinned(&extra);
    for offset in [derived, derived + 32, first + 16, rows + 24] {
        let mut changed = bytes.to_vec();
        changed[offset] ^= 1;
        refuse_even_if_repinned(&changed);
    }
    let mut bad_count = bytes.to_vec();
    bad_count[count..first].copy_from_slice(&u16::MAX.to_le_bytes());
    refuse_even_if_repinned(&bad_count);
    let mut bad_assets = bytes.to_vec();
    bad_assets[first + 56..rows].copy_from_slice(&u16::MAX.to_le_bytes());
    refuse_even_if_repinned(&bad_assets);
    let mut wrong_len = bytes.to_vec();
    wrong_len[first + 48..first + 56].copy_from_slice(&4u64.to_le_bytes());
    refuse_even_if_repinned(&wrong_len);
    let mut repeated_group = bytes.to_vec();
    repeated_group[second..second + 16].copy_from_slice(&LEFT);
    refuse_even_if_repinned(&repeated_group);
    let mut out_of_order = bytes.to_vec();
    out_of_order[rows..rows + 16].copy_from_slice(&C);
    refuse_even_if_repinned(&out_of_order);
    let mut overflow = bytes.to_vec();
    overflow[rows + 16..rows + 24].copy_from_slice(&u64::MAX.to_le_bytes());
    refuse_even_if_repinned(&overflow);
}