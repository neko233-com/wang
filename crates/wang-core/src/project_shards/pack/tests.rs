use super::*;
use crate::project_shards::catalog::{CatalogRoot, MAX_CATALOG_PAGE_BYTES};
use std::{collections::BTreeMap, io::Cursor};

const NS: &str = "studio.game";
const FIRST: AssetId = [1; 16];
const TAIL: AssetId = [2; 16];
const INDEPENDENT: AssetId = [9; 16];
const LEFT: GroupId = [41; 16];
const RIGHT: GroupId = [42; 16];

fn fp(id: AssetId, content: &[u8]) -> AssetFingerprint {
    AssetFingerprint { id, len: content.len() as u64, digest: Sha256::digest(content).into() }
}

#[derive(Default)]
struct MemoryStore {
    by_key: BTreeMap<String, (ShardObject, Vec<u8>)>,
    retained: Vec<ShardObject>,
    sealed: Vec<ShardObject>,
    begins: usize,
}

impl PackStore for MemoryStore {
    type Stage = Vec<u8>;

    fn begin_shard(&mut self) -> io::Result<Self::Stage> {
        self.begins += 1;
        Ok(Vec::new())
    }

    fn seal_shard(&mut self, stage: Self::Stage, object: ShardObject) -> io::Result<()> {
        let digest: [u8; 32] = Sha256::digest(&stage).into();
        assert_eq!((stage.len() as u64, digest), (object.len, object.digest));
        let resident = self.by_key.entry(object.key()).or_insert_with(|| (object, stage.clone()));
        assert_eq!(&resident.1, &stage);
        self.sealed.push(object);
        Ok(())
    }

    fn confirm_retained(&mut self, object: ShardObject) -> io::Result<()> {
        // The only writer above verifies bytes and will not replace them.
        // This custody lookup touches no retained payload.
        if self.by_key.get(&object.key()).is_none_or(|entry| entry.0 != object) {
            return Err(io::ErrorKind::NotFound.into());
        }
        self.retained.push(object);
        Ok(())
    }
}

fn read_asset(snapshot: &PackDescriptor, store: &MemoryStore, id: AssetId, expected: &[u8]) {
    let root = CatalogRoot::open(snapshot.namespace(), snapshot.root().digest(), snapshot.root().bytes()).unwrap();
    let mut shards: Vec<_> = snapshot.objects().map(|object| {
        let stored = &store.by_key[&object.key()].1;
        Cursor::new(stored.as_slice())
    }).collect();
    let mut page = vec![0; MAX_CATALOG_PAGE_BYTES];
    let mut actual = vec![0; expected.len()];
    root.read_asset_at(id, 0, &mut actual, &mut page, |digest, scratch| {
        let page = snapshot.pages().iter().find(|page| page.digest() == *digest).unwrap().bytes();
        scratch[..page.len()].copy_from_slice(page);
        Ok(page.len())
    }, shards.as_mut_slice()).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn incremental_pack_grows_one_early_asset_without_materializing_peer() {
    let first = b"a";
    let grown = b"ab";
    let tail = b"tail";
    let independent = b"independent";
    let a_left = [fp(FIRST, first), fp(TAIL, tail)];
    let b_left = [fp(FIRST, grown), fp(TAIL, tail)];
    let right = [fp(INDEPENDENT, independent)];
    let groups = |left| [PackGroup { id: LEFT, assets: left }, PackGroup { id: RIGHT, assets: &right }];
    let mut store = MemoryStore::default();
    let build_a = prepare_pack(NS, &groups(&a_left), None, &mut store, |group, asset| {
        Ok(Cursor::new(match (group, asset) {
            (LEFT, FIRST) => first.as_slice(),
            (LEFT, TAIL) => tail.as_slice(),
            (RIGHT, INDEPENDENT) => independent.as_slice(),
            _ => panic!("unexpected baseline asset"),
        }))
    }).unwrap();
    let a = build_a.descriptor;
    let a_digest = a.digest();
    let a_right = a.objects().nth(1).unwrap();
    let mut opens = Vec::new();
    let build_b = prepare_pack(NS, &groups(&b_left), Some(&a), &mut store, |group, asset| {
        opens.push((group, asset));
        Ok(Cursor::new(match (group, asset) {
            (LEFT, FIRST) => grown.as_slice(),
            (LEFT, TAIL) => tail.as_slice(),
            _ => panic!("the unaffected group must not be materialized"),
        }))
    }).unwrap();
    let b = build_b.descriptor;
    let b_right = b.objects().nth(1).unwrap();
    assert_eq!(a_right.key(), b_right.key());
    assert_eq!(a_right, b_right);
    let actual_digest: [u8; 32] = Sha256::digest(&store.by_key[&b_right.key()].1).into();
    assert_eq!(actual_digest, a_right.digest);
    assert_eq!(store.retained, [a_right]);
    assert_eq!(store.sealed.len(), 3);
    assert_eq!(store.sealed[2], b.objects().next().unwrap());
    assert_eq!(opens, [(LEFT, FIRST), (LEFT, TAIL)]);
    assert_eq!(store.begins, 3);
    assert_eq!(build_a.stats, PackStats {
        changed_shards: 2, reused_shards: 0, changed_shard_bytes: 16, peak_stage_bytes: 11,
    });
    assert_eq!(build_b.stats, PackStats {
        changed_shards: 1, reused_shards: 1, changed_shard_bytes: 6, peak_stage_bytes: 6,
    });
    assert_ne!(a.root().digest(), b.root().digest());
    assert_ne!(a.pages()[1].digest(), b.pages()[1].digest(), "B's absolute offset moved, not its payload");
    assert_eq!(a.digest(), a_digest);
    assert_ne!(a.digest(), b.digest());
    for (snapshot, earlier) in [(&a, first.as_slice()), (&b, grown.as_slice())] {
        read_asset(snapshot, &store, FIRST, earlier);
        read_asset(snapshot, &store, TAIL, tail);
        read_asset(snapshot, &store, INDEPENDENT, independent);
    }

    // Retention cannot be inferred from the previous descriptor alone.
    store.by_key.remove(&a_right.key());
    let before = store.begins;
    assert_eq!(prepare_pack(NS, &groups(&b_left), Some(&a), &mut store, |_, _| -> io::Result<Cursor<&[u8]>> {
        panic!("missing retained peer must fail before changed work begins")
    }).unwrap_err().kind(), io::ErrorKind::NotFound);
    assert_eq!(before, store.begins);
    assert_eq!(a_digest, a.digest());
}

#[test]
fn pack_writes_in_fixed_chunks_and_rejects_bad_source_before_seal() {
    let fixed = vec![7; PACK_BUFFER_BYTES + 1];
    let good = [fp(FIRST, &fixed)];
    let groups = [PackGroup { id: LEFT, assets: &good }];
    let mut store = MemoryStore::default();
    // Move the observed read log into the returned reader without borrowing
    // mutable captured state across the FnMut boundary.
    let requests = std::cell::RefCell::new(Vec::new());
    struct Witness<'a>(Cursor<&'a [u8]>, &'a std::cell::RefCell<Vec<usize>>);
    impl Read for Witness<'_> {
        fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
            assert!(dst.len() <= PACK_BUFFER_BYTES);
            self.1.borrow_mut().push(dst.len());
            self.0.read(dst)
        }
    }
    let packed = prepare_pack(NS, &groups, None, &mut store, |_, _| Ok(Witness(Cursor::new(fixed.as_slice()), &requests))).unwrap();
    assert_eq!(*requests.borrow(), [PACK_BUFFER_BYTES, 1, 1]);
    assert_eq!(packed.stats.peak_stage_bytes, good[0].len);
    assert_eq!(store.sealed.len(), 1);
    assert_eq!(store.by_key.len(), 1);
    let mut excess = fixed.clone();
    excess.push(9);
    let mut wrong = fixed.clone();
    wrong[0] ^= 1;
    for (data, reason) in [
        (&fixed[..fixed.len() - 1], io::ErrorKind::UnexpectedEof),
        (excess.as_slice(), io::ErrorKind::InvalidData),
        (wrong.as_slice(), io::ErrorKind::InvalidData),
    ] {
        assert_eq!(prepare_pack(NS, &groups, None, &mut store, |_, _| Ok(Cursor::new(data)))
            .unwrap_err().kind(), reason);
    }
    assert_eq!(store.begins, 4);
    assert_eq!(store.sealed.len(), 1);
    assert_eq!(store.by_key.len(), 1);

    let excessive = [AssetFingerprint { len: MAX_SHA256_MESSAGE_BYTES + 1, ..good[0] }];
    let invalid_shard = [PackGroup { id: LEFT, assets: &excessive }];
    assert_eq!(prepare_pack(NS, &invalid_shard, None, &mut store, |_, _| -> io::Result<Cursor<&[u8]>> {
        panic!("oversized single shard must never materialize")
    }).unwrap_err().kind(), io::ErrorKind::InvalidInput);

    let assets: Vec<_> = (0u8..9).map(|id| AssetFingerprint {
        id: [id; 16],
        len: if id == 8 { 8 } else { MAX_SHA256_MESSAGE_BYTES },
        digest: [0; 32],
    }).collect();
    let overflowing: Vec<_> = assets.iter().map(|asset| PackGroup {
        id: asset.id, assets: std::slice::from_ref(asset),
    }).collect();
    assert_eq!(prepare_pack(NS, &overflowing, None, &mut store, |_, _| -> io::Result<Cursor<&[u8]>> {
        panic!("overflowing aggregate must never materialize")
    }).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert_eq!(store.begins, 4);
    assert_eq!(store.retained.len(), 0);
    // Two valid individual hash messages can exceed the per-message bound
    // in aggregate. Exercise only plan validation, never stream these sizes.
    assert_eq!(validate_pack(NS, &overflowing[..2], None).unwrap(),
        [MAX_SHA256_MESSAGE_BYTES, MAX_SHA256_MESSAGE_BYTES]);
}