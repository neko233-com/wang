use super::*;
use crate::project_shards::pack::AssetFingerprint;
use std::io::Cursor;

const NS: &str = "studio.game";
const FIXTURE: &str = "wang-pack-local-fixture";
const ENV: &str = "WANG_TEST_PACK_LOCAL_DIR";
const CAP: u64 = 4 * 1024 * 1024;
const LEFT: GroupId = [1; 16];
const RIGHT: GroupId = [2; 16];
const A: AssetId = [11; 16];
const B: AssetId = [22; 16];

struct Fixture { root: PathBuf }

impl Fixture {
    fn open() -> Self { Self::open_with(ENV) }

    fn open_with(env: &str) -> Self {
        let parent = PathBuf::from(std::env::var_os(env).expect("provision an exact empty local runner directory"));
        plain_path(&parent).expect("use a canonical private local directory");
        assert!(fs::read_dir(&parent).unwrap().next().is_none());
        let root = parent.join(FIXTURE);
        fs::create_dir(&root).unwrap();
        let fixture = Self { root };
        File::options().create_new(true).write(true).open(fixture.root.join(WRITER)).unwrap();
        for leaf in [SHARDS, CATALOG] { fs::create_dir(fixture.root.join(leaf)).unwrap(); }
        fixture
    }

    fn inventory(&self) -> (Vec<PathBuf>, u64) {
        let mut paths = Vec::new();
        let mut bytes = 0;
        for (leaf, allowed) in [(SHARDS, &["bin"][..]), (CATALOG, &["page", "root", "pack", "receipt"][..])] {
            for entry in fs::read_dir(self.root.join(leaf)).unwrap() {
                let entry = entry.unwrap();
                let name = entry.file_name();
                let (stem, suffix) = name.to_str().unwrap().split_once('.').expect("digest-named artifact");
                assert!(stem.len() == 64 && stem.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
                assert!(allowed.contains(&suffix));
                let meta = entry.metadata().unwrap();
                assert!(meta.is_file());
                bytes += meta.len();
                paths.push(entry.path());
            }
        }
        paths.sort();
        assert!(bytes <= CAP, "fixture footprint {bytes} exceeds cap");
        (paths, bytes)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Exact newly owned subroot, fixed leaf directories, no recursion.
        // This fixture requires private custody with no external writers.
        // Do not traverse reparse points or delete unexpected names; any
        // unidentified stage is deliberately not on the cleanup roster.
        for (leaf, allowed) in [(SHARDS, &["bin"][..]), (CATALOG, &["page", "root", "pack", "receipt"][..])] {
            let dir = self.root.join(leaf);
            if plain_path(&dir).is_err() { continue; }
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let recognized = name.to_str().and_then(|name| name.split_once('.'))
                        .is_some_and(|(stem, suffix)| stem.len() == 64
                            && stem.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
                            && allowed.contains(&suffix));
                    if recognized && file_options(FILE_SHARE_READ).read(true).open(entry.path())
                        .and_then(|file| identify(&file, false)).is_ok()
                    {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
            let _ = fs::remove_dir(&dir);
        }
        if plain_path(&self.root).is_ok() {
            let _ = fs::remove_file(self.root.join(WRITER));
            let _ = fs::remove_dir(&self.root);
        }
    }
}

fn fp(id: AssetId, bytes: &[u8]) -> AssetFingerprint {
    AssetFingerprint { id, digest: Sha256::digest(bytes).into(), len: bytes.len() as u64 }
}

fn exact_manifest(root: &Path, snapshot: &LocalSnapshot) -> u64 {
    let manifest = fs::read(root.join(&snapshot.manifest_key)).unwrap();
    assert_eq!(<[u8; 32]>::from(Sha256::digest(&manifest)), snapshot.manifest_sha256);
    let mut wire = manifest.strip_prefix(b"WANG.resource.local\0\x01").unwrap();
    let namespace_bytes = usize::from(wire[0]);
    wire = &wire[1..];
    assert_eq!(&wire[..namespace_bytes], NS.as_bytes());
    wire = &wire[namespace_bytes..];
    assert_eq!(wire[..32], snapshot.descriptor.digest());
    assert_eq!(wire[32..64], snapshot.descriptor.root().digest());
    assert_eq!(u16::from_le_bytes(wire[64..66].try_into().unwrap()) as usize, 2);
    wire = &wire[66..];
    assert_eq!(wire.len(), 80);
    for (row, object) in wire.chunks_exact(40).zip(snapshot.descriptor.objects()) {
        assert_eq!(&row[..32], &object.digest);
        assert_eq!(u64::from_le_bytes(row[32..40].try_into().unwrap()), object.len);
    }
    for (artifact, suffix) in snapshot.descriptor.pages().iter().map(|page| (page, "page"))
        .chain(std::iter::once((snapshot.descriptor.root(), "root")))
    {
        let path = root.join(CATALOG).join(format!("{}.{}", hex::encode(artifact.digest()), suffix));
        assert_eq!(fs::read(path).unwrap(), artifact.bytes());
    }
    manifest.len() as u64
}

#[test]
#[ignore = "requires an explicitly provisioned empty local Win64 runner directory"]
fn real_local_pack_reuses_exact_peer_and_accounts_owned_stage() {
    let fixture = Fixture::open();
    let parent = fixture.root.parent().unwrap().to_owned();
    let mut store = LocalPackStore::open(&fixture.root).unwrap();
    assert!(LocalPackStore::open(&fixture.root).is_err(), "only one cooperating writer");
    let a = [fp(A, b"small")];
    let grown = [fp(A, b"small!")];
    let b = [fp(B, b"independent")];
    let groups = |left| [PackGroup { id: LEFT, assets: left }, PackGroup { id: RIGHT, assets: &b }];
    let first = store.prepare(NS, &groups(&a), None, |group, id| {
        Ok(Cursor::new(match (group, id) {
            (LEFT, A) => b"small".as_slice(),
            (RIGHT, B) => b"independent".as_slice(),
            _ => panic!("unexpected baseline source"),
        }))
    }).unwrap();
    let baseline_meta = exact_manifest(&fixture.root, &first);
    let (files_a, bytes_a) = fixture.inventory();
    let original = first.descriptor.objects().nth(1).unwrap();
    let path = fixture.root.join(original.key());
    let volume = store.files.shards.id.volume;
    let identity_a = verify(&path, volume, original).unwrap();
    let mut acquired = Vec::new();
    let update = store.prepare(NS, &groups(&grown), Some(&first.descriptor), |group, id| {
        acquired.push((group, id));
        assert_eq!((group, id), (LEFT, A));
        Ok(Cursor::new(b"small!".as_slice()))
    }).unwrap();
    assert_eq!(acquired, [(LEFT, A)]);
    assert_eq!(update.disk.verified_retained_shards, 1);
    assert_eq!(update.pack.reused_shards, 1);
    let retained = update.descriptor.objects().nth(1).unwrap();
    assert_eq!(retained.key(), original.key());
    assert_eq!(retained, original);
    assert_eq!(verify(&path, volume, retained).unwrap(), identity_a);
    let changed = update.descriptor.objects().next().unwrap();
    assert_eq!(fs::read(fixture.root.join(changed.key())).unwrap(), b"small!");
    assert_eq!(update.pack.changed_shard_bytes, 6);
    assert_eq!(update.disk.newly_published_shard_bytes, 6);
    let update_meta = exact_manifest(&fixture.root, &update);
    let (files_b, bytes_b) = fixture.inventory();
    assert_eq!(bytes_b - bytes_a, 6 + update.disk.newly_published_metadata_bytes);
    assert_eq!(files_b.len() - files_a.len(), 5); // shard, 2 shifted pages, root, manifest
    assert_eq!(update.disk.peak_owned_stage_bytes, update_meta);
    assert_eq!(first.disk.peak_owned_stage_bytes, baseline_meta);
    assert_ne!(first.manifest_key, update.manifest_key);
    assert!(files_a.iter().all(|path| files_b.binary_search(path).is_ok()));
    assert!(!fixture.root.join("current").exists());
    assert_eq!(exact_manifest(&fixture.root, &first), baseline_meta);
    println!("pack local A/B: baseline_bytes={bytes_a} combined_bytes={bytes_b} changed_shard_bytes={} changed_metadata_bytes={} peak_owned_stage_bytes={}",
        update.disk.newly_published_shard_bytes, update.disk.newly_published_metadata_bytes,
        update.disk.peak_owned_stage_bytes);

    let wrong = [fp(A, b"wrong")];
    assert!(store.prepare(NS, &groups(&wrong), Some(&update.descriptor), |_, _| {
        Ok(Cursor::new(b"other".as_slice()))
    }).is_err());
    assert_eq!(fixture.inventory(), (files_b.clone(), bytes_b), "failed stage left a file");

    // Same-length corruption cannot be mistaken for exact retained custody.
    fs::write(&path, b"Independent").unwrap();
    assert!(store.prepare(NS, &groups(&grown), Some(&update.descriptor), |_, _| -> io::Result<Cursor<&[u8]>> {
        panic!("bad retained object must fail before source access")
    }).is_err());
    assert_eq!(fixture.inventory(), (files_b, bytes_b));
    assert_eq!(fs::read(&path).unwrap(), b"Independent");
    drop(store);
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned fixture must leave no residue");
}

struct OwnedSource { path: PathBuf, id: Identity }

impl OwnedSource {
    fn create(root: &Path, name: &str, bytes: &[u8]) -> Self {
        let path = root.join(name);
        let mut file = file_options(0).read(true).write(true).create_new(true).open(&path).unwrap();
        let id = identify(&file, false).unwrap();
        file.write_all(bytes).unwrap();
        Self { path, id }
    }

    fn replace_bytes(&self, bytes: &[u8]) {
        let mut file = file_options(0).read(true).write(true).open(&self.path).unwrap();
        assert_eq!(identify(&file, false).unwrap(), self.id);
        file.set_len(0).unwrap();
        file.write_all(bytes).unwrap();
    }
}

impl Drop for OwnedSource {
    fn drop(&mut self) {
        if self.path.parent().is_some_and(|p| plain_path(p).is_ok())
            && file_options(FILE_SHARE_READ).read(true).open(&self.path)
                .and_then(|file| identify(&file, false)).is_ok_and(|id| self.id == id)
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[test]
#[ignore = "requires a separately provisioned empty local Win64 runner directory"]
fn real_local_v2_receipt_reopens_and_reuses_exact_peer_without_source() {
    let fixture = Fixture::open_with("WANG_TEST_PACK_RECEIPT_DIR");
    let parent = fixture.root.parent().unwrap().to_owned();
    let a_source = OwnedSource::create(&fixture.root, "first-input", b"small");
    let b_source = OwnedSource::create(&fixture.root, "peer-input", b"independent");
    let b_missing = b_source.path.clone();
    let a = [fp(A, b"small")];
    let grown = [fp(A, b"small!")];
    let b = [fp(B, b"independent")];
    let groups = |left| [PackGroup { id: LEFT, assets: left }, PackGroup { id: RIGHT, assets: &b }];
    let (known_digest, a_manifest, a_pack, b_peer, peer_id, a_receipt_id, bytes_a) = {
        let mut store = LocalPackStore::open(&fixture.root).unwrap();
        let baseline = store.prepare(NS, &groups(&a), None, |group, id| {
            file_options(FILE_SHARE_READ).read(true).open(match (group, id) {
                (LEFT, A) => &a_source.path,
                (RIGHT, B) => &b_source.path,
                _ => panic!("unexpected source"),
            })
        }).unwrap();
        let receipt = store.write_reuse_receipt(&baseline.descriptor).unwrap();
        assert_eq!(receipt.disk.newly_published_metadata_bytes, receipt.len);
        assert_eq!(receipt.disk.peak_owned_stage_bytes, receipt.len);
        let volume = store.files.catalog.id.volume;
        let receipt_path = fixture.root.join(&receipt.key);
        let receipt_object = ShardObject { digest: receipt.sha256, len: receipt.len };
        let receipt_id = verify(&receipt_path, volume, receipt_object).unwrap();
        let repeat = store.write_reuse_receipt(&baseline.descriptor).unwrap();
        assert_eq!(repeat.sha256, receipt.sha256);
        assert_eq!(repeat.key, receipt.key);
        assert_eq!(repeat.disk, DiskStats::default(), "add-only repeat needs no stage");
        assert_eq!(verify(&receipt_path, volume, receipt_object).unwrap(), receipt_id);
        let peer = baseline.descriptor.objects().nth(1).unwrap();
        let peer_id = verify(&fixture.root.join(peer.key()), volume, peer).unwrap();
        let (_, disk_bytes) = fixture.inventory();
        assert!(disk_bytes + 5 + 11 <= CAP);
        (receipt.sha256, baseline.manifest_sha256, baseline.descriptor.digest(), peer, peer_id, receipt_id, disk_bytes)
    }; // Close all A-side descriptors, file handles and writer fence.
    a_source.replace_bytes(b"small!");
    drop(b_source);
    assert!(!b_missing.exists(), "the peer source is physically unavailable");

    let mut store = LocalPackStore::open(&fixture.root).unwrap();
    assert!(store.read_reuse_receipt(NS, a_manifest).is_err(), "a V1 manifest is never a V2 prior");
    assert!(store.read_reuse_receipt("studio.other", known_digest).is_err());
    let prior = store.read_reuse_receipt(NS, known_digest).unwrap();
    assert_eq!(prior.digest(), a_pack);
    assert_eq!(prior.objects().nth(1), Some(b_peer));
    let mut acquired = Vec::new();
    let update = store.prepare(NS, &groups(&grown), Some(&prior), |group, id| {
        acquired.push((group, id));
        let path = match (group, id) { (LEFT, A) => &a_source.path, _ => &b_missing };
        file_options(FILE_SHARE_READ).read(true).open(path)
    }).unwrap();
    let new_receipt = store.write_reuse_receipt(&update.descriptor).unwrap();
    assert_eq!(acquired, [(LEFT, A)]);
    assert_eq!(update.disk.verified_retained_shards, 1);
    assert_eq!(update.pack.reused_shards, 1);
    assert_eq!(update.descriptor.objects().nth(1), Some(b_peer));
    let volume = store.files.catalog.id.volume;
    assert_eq!(verify(&fixture.root.join(b_peer.key()), volume, b_peer).unwrap(), peer_id);
    assert_eq!(update.disk.newly_published_shard_bytes, 6);
    assert_eq!(exact_manifest(&fixture.root, &update), update.disk.peak_owned_stage_bytes);
    assert_ne!(new_receipt.sha256, known_digest);
    assert_eq!(new_receipt.disk.newly_published_metadata_bytes, new_receipt.len);
    assert_eq!(new_receipt.disk.peak_owned_stage_bytes, new_receipt.len);
    assert_eq!(store.read_reuse_receipt(NS, new_receipt.sha256).unwrap().digest(), update.descriptor.digest());
    assert_eq!(store.read_reuse_receipt(NS, known_digest).unwrap().digest(), a_pack);
    let old_receipt_path = fixture.root.join(CATALOG).join(format!("{}.receipt", hex::encode(known_digest)));
    let len = fs::metadata(&old_receipt_path).unwrap().len();
    assert_eq!(verify(&old_receipt_path, volume, ShardObject { digest: known_digest, len }).unwrap(), a_receipt_id);
    assert!(!fixture.root.join("current").exists());
    let (_, bytes_b) = fixture.inventory();
    assert_eq!(bytes_b - bytes_a,
        6 + update.disk.newly_published_metadata_bytes + new_receipt.disk.newly_published_metadata_bytes);
    assert!(bytes_b + 6 <= CAP);
    println!("closed/reopened local receipt A/B (one process): combined={bytes_b}, changed_shard={}, changed_catalog={}, changed_receipt={}, peak_owned_stage={}",
        update.disk.newly_published_shard_bytes, update.disk.newly_published_metadata_bytes,
        new_receipt.disk.newly_published_metadata_bytes,
        update.disk.peak_owned_stage_bytes.max(new_receipt.disk.peak_owned_stage_bytes));

    // Exact independently pinned bytes, not a trusted path name alone.
    let bad_pin = [0x55; 32];
    let name = format!("{}.receipt", hex::encode(bad_pin));
    let bad_file = OwnedSource::create(&fixture.root.join(CATALOG), &name, b"bad receipt");
    assert_eq!(store.read_reuse_receipt(NS, bad_pin).unwrap_err().kind(), io::ErrorKind::InvalidData);
    drop(bad_file);

    drop(store);
    drop(a_source);
    drop(fixture);
    assert!(fs::read_dir(parent).unwrap().next().is_none(), "owned fixture must leave no residue");
}
