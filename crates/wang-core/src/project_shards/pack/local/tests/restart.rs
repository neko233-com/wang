//! Separate, terminal runner phases. This does not launch or wait for other
//! processes; the runner must observe A's terminal before starting B and do
//! exact identity-checked cleanup only after B's terminal.
use super::*;

const ENV_ROOT: &str = "WANG_TEST_PACK_RESTART_DIR";
const ENV_PHASE: &str = "WANG_TEST_PACK_RESTART_PHASE";
const ENV_PRIOR: &str = "WANG_TEST_PACK_RESTART_PRIOR_SHA";
const ENV_A_PEER: &str = "WANG_TEST_PACK_RESTART_A_PEER_ID";
const ENV_A_PID: &str = "WANG_TEST_PACK_RESTART_A_PID";
const FIRST_INPUT: &str = "restart-first-input";
const PEER_INPUT: &str = "restart-peer-input";

// Fixed independent wire pins for exactly these two asset groups, not values
// read from whatever path the runner happens to supply. Keep the old receipt
// separate from the new one and require the runner to pin A explicitly.
const A_RECEIPT: &str = "b8e0946a2fb4909dad855923788707ca21efa728f9d7da746a4c2746160b33e7";
const B_RECEIPT: &str = "7e7917709d8253f019a5b7de4530a778e2d3fa2f16f1db9490abe827443fac0e";
const PEER: &str = "shards/0275fca08c216c77b2a122787b6491a6796ab293e4097e5d62162c0ed4910f08.bin";
const A_FILES: [(&str, u64); 7] = [
    ("shards/81db8ebbbbc69c6c6ad4a6aa92b76e0c08af547da236b9e2c9dbe1d8285a8130.bin", 5),
    (PEER, 11),
    ("catalog/e3cc162afce137c79638cdf1f60b78d6c179ea2b9f94101d6e47299f4920b66e.page", 78),
    ("catalog/58d45fc4680722f9db6bb23bb560a17b34f39acb87423fb4aee294dbb6155c5a.page", 78),
    ("catalog/8d4f072e491d41b64dbd0081501a472698887a990ee3bc002ee3cfe276cf1be6.root", 153),
    ("catalog/5ba97653fa6d461dfdc45e87432b3b508e172860deb5b4c783d619a04db4ab5c.pack", 179),
    ("catalog/b8e0946a2fb4909dad855923788707ca21efa728f9d7da746a4c2746160b33e7.receipt", 329),
];
const B_FILES: [(&str, u64); 7] = [
    ("shards/1ca0287802b1c327fce722d3a654551344488fd35bf3daf4e796db6703ac5571.bin", 6),
    (PEER, 11),
    ("catalog/710380bb49cd2755a528918a5fb9e72579986556206ca0e319a6be7ee39b2d82.page", 78),
    ("catalog/577971e6db99875f3e18767aaa33111accc5aeebbd3314c5bf103f737cc7faad.page", 78),
    ("catalog/57079cce86c9747a25bf468be1efe54017af138e1af0273a679672c825a5e21a.root", 153),
    ("catalog/272d0d3b332425d676092560be51e0908bb6010f96bfa37581ebc618bba5f635.pack", 179),
    ("catalog/7e7917709d8253f019a5b7de4530a778e2d3fa2f16f1db9490abe827443fac0e.receipt", 329),
];

fn phase(expected: &str) -> PathBuf {
    assert_eq!(std::env::var(ENV_PHASE).as_deref(), Ok(expected));
    let root = PathBuf::from(std::env::var_os(ENV_ROOT).expect("dedicated canonical local fixture root"));
    plain_path(&root).unwrap();
    root
}

fn identity(id: Identity) -> String { format!("{:08x}:{:016x}", id.volume, id.file) }

fn verify_ledger(root: &Path, update: bool) -> (Vec<(String, Identity)>, u64) {
    let store = HeldDir::open(root.to_owned()).unwrap();
    let volume = store.id.volume;
    let mut expected: std::collections::BTreeMap<&str, u64> = A_FILES.into_iter().collect();
    if update { expected.extend(B_FILES); }
    let mut records = Vec::new();
    let mut bytes = 0;
    for (key, len) in expected {
        let path = root.join(key);
        let digest_key = path.file_stem().unwrap().to_str().unwrap();
        let digest = hex::decode(digest_key).unwrap().try_into().unwrap();
        let id = verify(&path, volume, ShardObject { digest, len }).unwrap();
        records.push((key.to_owned(), id));
        bytes += len;
    }
    // Enumerate only to detect leftovers, never as cleanup authority.
    let mut fact = Vec::new();
    for leaf in [SHARDS, CATALOG] {
        let dir = HeldDir::open(root.join(leaf)).unwrap();
        assert_eq!(dir.id.volume, volume);
        for entry in fs::read_dir(&dir.path).unwrap() {
            let name = entry.unwrap().file_name();
            fact.push(format!("{leaf}/{}", name.to_str().unwrap()));
        }
    }
    fact.sort();
    assert_eq!(fact, records.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>());
    let mut top: Vec<_> = fs::read_dir(root).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    top.sort();
    assert_eq!(top, [CATALOG, SHARDS, WRITER].map(std::ffi::OsString::from));
    assert!(bytes <= CAP);
    (records, bytes)
}

fn emit(phase: &str, root: &Path, files: &[(String, Identity)]) {
    // No cleanup actions occur here. The runner must re-open these exact
    // names and compare IDs under its independently owned root before any
    // deletion. The fixture has no receipt-selected path or wildcard cleanup.
    for dir in [".", SHARDS, CATALOG] {
        let path = if dir == "." { root.to_owned() } else { root.join(dir) };
        let held = HeldDir::open(path).unwrap();
        println!("D08_LEDGER\t{phase}\tdir\t{dir}\t0\t{}", identity(held.id));
    }
    let lock = file_options(FILE_SHARE_READ).read(true).open(root.join(WRITER)).unwrap();
    let id = identify(&lock, false).unwrap();
    assert_eq!(lock.metadata().unwrap().len(), 0);
    println!("D08_LEDGER\t{phase}\tfile\t{WRITER}\t0\t{}", identity(id));
    for (key, id) in files {
        let len = A_FILES.into_iter().chain(B_FILES).find_map(|(name, len)| (name == key.as_str()).then_some(len)).unwrap();
        println!("D08_LEDGER\t{phase}\tfile\t{key}\t{len}\t{}", identity(*id));
    }
}

#[test]
#[ignore = "run only as phase A in a fresh dedicated Win64 runner process"]
fn real_local_v2_receipt_phase_a_publishes_and_hands_off() {
    let parent = phase("A");
    for key in [ENV_PRIOR, ENV_A_PEER, ENV_A_PID] {
        assert!(std::env::var_os(key).is_none(), "unexpected phase B input on A");
    }
    let fixture = Fixture::open_with(ENV_ROOT);
    assert_eq!(fixture.root, parent.join(FIXTURE));
    let first = OwnedSource::create(&fixture.root, FIRST_INPUT, b"small");
    let peer = OwnedSource::create(&fixture.root, PEER_INPUT, b"independent");
    let a = [fp(A, b"small")];
    let b = [fp(B, b"independent")];
    let groups = [PackGroup { id: LEFT, assets: &a }, PackGroup { id: RIGHT, assets: &b }];
    let mut store = LocalPackStore::open(&fixture.root).unwrap();
    let baseline = store.prepare(NS, &groups, None, |group, id| {
        file_options(FILE_SHARE_READ).read(true).open(match (group, id) {
            (LEFT, A) => &first.path,
            (RIGHT, B) => &peer.path,
            _ => panic!("unexpected phase A source"),
        })
    }).unwrap();
    fixture.remember_snapshot(&baseline);
    let receipt = store.write_reuse_receipt(&baseline.descriptor).unwrap();
    fixture.remember_receipt(&receipt);
    assert_eq!(hex::encode(receipt.sha256), A_RECEIPT);
    assert_eq!(baseline.disk.newly_published_shard_bytes, 16);
    assert_eq!(baseline.disk.newly_published_metadata_bytes, 488);
    assert_eq!(receipt.disk.peak_owned_stage_bytes, 329);
    assert_eq!(baseline.descriptor.objects().nth(1).unwrap().key(), PEER);
    assert!(833 + 5 + 11 <= CAP);
    drop(store);
    drop(first);
    drop(peer);
    let (files, bytes) = verify_ledger(&fixture.root, false);
    assert_eq!(bytes, 833);
    let peer_id = files.iter().find(|(key, _)| key.as_str() == PEER).unwrap().1;
    emit("A", &fixture.root, &files);
    println!("D08_PHASE_A\tpid={}\tprior_sha={A_RECEIPT}\tpeer_id={}\tstore_bytes={bytes}",
        std::process::id(), identity(peer_id));
    fixture.hand_off();
}

#[test]
#[ignore = "run only as phase B after the separate phase-A process has exited"]
fn real_local_v2_receipt_phase_b_reuses_after_terminal_handoff() {
    let parent = phase("B");
    let prior_sha = std::env::var(ENV_PRIOR).expect("runner must explicitly pin the phase-A receipt");
    assert_eq!(prior_sha, A_RECEIPT);
    let prior_digest = hex::decode(prior_sha).unwrap().try_into().unwrap();
    let a_pid = std::env::var(ENV_A_PID).unwrap().parse::<u32>().unwrap();
    assert_ne!(std::process::id(), a_pid, "the runner must use independent processes");
    let peer_id = std::env::var(ENV_A_PEER).expect("phase-A physical peer identity");
    let root = parent.join(FIXTURE);
    let (old, baseline_bytes) = verify_ledger(&root, false);
    assert_eq!(baseline_bytes, 833);
    let peer_path = root.join(PEER);
    let old_peer = old.iter().find(|(key, _)| key.as_str() == PEER).unwrap().1;
    assert_eq!(identity(old_peer), peer_id);
    let absent = root.join(PEER_INPUT);
    assert_eq!(fs::symlink_metadata(&absent).unwrap_err().kind(), io::ErrorKind::NotFound);
    let grown = OwnedSource::create(&root, FIRST_INPUT, b"small!");
    assert!(1656 + 6 <= CAP);
    let a = [fp(A, b"small!")];
    let b = [fp(B, b"independent")]; // trusted fingerprint, no peer source file
    let groups = [PackGroup { id: LEFT, assets: &a }, PackGroup { id: RIGHT, assets: &b }];
    let mut store = LocalPackStore::open(&root).unwrap();
    let prior = store.read_reuse_receipt(NS, prior_digest).unwrap();
    let peer = prior.objects().nth(1).unwrap();
    assert_eq!(peer.key(), PEER);
    let mut acquired = Vec::new();
    let update = store.prepare(NS, &groups, Some(&prior), |group, id| {
        acquired.push((group, id));
        let path = if (group, id) == (LEFT, A) { &grown.path } else { &absent };
        file_options(FILE_SHARE_READ).read(true).open(path)
    }).unwrap();
    assert_eq!(acquired, [(LEFT, A)]);
    assert_eq!(update.disk.verified_retained_shards, 1);
    assert_eq!(update.descriptor.objects().nth(1), Some(peer));
    assert_eq!(verify(&peer_path, old_peer.volume, peer).unwrap(), old_peer);
    let receipt = store.write_reuse_receipt(&update.descriptor).unwrap();
    assert_eq!(hex::encode(receipt.sha256), B_RECEIPT);
    assert_eq!(store.read_reuse_receipt(NS, prior_digest).unwrap().digest(), prior.digest());
    assert_eq!(store.read_reuse_receipt(NS, receipt.sha256).unwrap().digest(), update.descriptor.digest());
    assert_eq!(update.disk.newly_published_shard_bytes, 6);
    assert_eq!(update.disk.newly_published_metadata_bytes, 488);
    assert_eq!(receipt.disk.newly_published_metadata_bytes, 329);
    let peak = receipt.disk.peak_owned_stage_bytes.max(update.disk.peak_owned_stage_bytes);
    assert_eq!(peak, 329);
    drop(store);
    drop(grown);
    let (files, bytes) = verify_ledger(&root, true);
    assert_eq!(bytes, 1656);
    assert!(old.iter().all(|entry| files.binary_search_by(|(key, _)| key.cmp(&entry.0))
        .is_ok_and(|pos| files[pos].1 == entry.1)), "A's exact object identities must survive B");
    emit("B", &root, &files);
    println!("D08_PHASE_B\tpid={}\tprior_sha={A_RECEIPT}\tnew_sha={B_RECEIPT}\tpeer_id={peer_id}\tcombined_bytes={bytes}\tchanged_shard=6\tchanged_catalog=488\tchanged_receipt=329\tpeak_stage={peak}",
        std::process::id());
    // Intentionally no cleanup before this process exits. The runner must
    // verify both terminal receipts and the matched literal ID ledger first.
}
