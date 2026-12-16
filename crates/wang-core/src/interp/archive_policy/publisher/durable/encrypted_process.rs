//! Ignored Win64 encrypted App phases. The external fixture runner starts
//! one process per selector, retains independent pins, and owns cleanup.
//! Only cooperating test-root custody; no default storage or production trust.

use super::*;
use super::tests::{package, signed};
use crate::{
    host::BufferHost,
    wanglib::publisher::{
        activation_record::store::file_fixture::{runner_root, FileLease, TINY},
        encrypted::{seal_publisher_snapshot, EncryptedPublisherError},
    },
};
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::{ffi::OsStr, fs, path::Path};

const ROOT_KEY: [u8; 32] = [93; 32]; // synthetic fixture, never a deployment credential
const RECIPIENT: [u8; 16] = [94; 16];
const EPOCH: u32 = 9;
const A: &str = "fn main() -> int32 { let health: int32 = 100; return health - 23; }";
const B: &str = "fn main() -> int32 { let health: int32 = 100; return health - 18; }";
const PHASE: &str = "WANG_TEST_ENCRYPTED_APP_PHASE";
const A_WIRE: &str = "WANG_TEST_ENCRYPTED_APP_A_WIRE_SHA256";
const B_WIRE: &str = "WANG_TEST_ENCRYPTED_APP_B_WIRE_SHA256";
const PRIOR: &str = "WANG_TEST_ENCRYPTED_APP_PRIOR_SHA256";

/// The real W168 held Win64 lease owns the fixture writer fence. A logical
/// transaction borrows that same lease; it never opens/reacquires another.
/// This witness always uses a non-reentrant memory-only BufferHost and quiet
/// Apps, not arbitrary host callbacks under the persistent fixture fence.
struct Fence<'r>(FileLease<'r>);
struct Borrow<'t, 'r>(&'t mut FileLease<'r>);

impl<'r> OwnerFence for Fence<'r> {
    type Transaction<'t> = Borrow<'t, 'r> where Self: 't;
    fn begin(&mut self) -> Result<Self::Transaction<'_>, Unavailable> { Ok(Borrow(&mut self.0)) }
}

impl Lease for Borrow<'_, '_> {
    fn slot(&mut self) -> Result<store::Slot, Unavailable> { self.0.slot() }
    fn wire(&mut self, digest: &[u8; 32], max: usize) -> Result<Vec<u8>, Unavailable> {
        self.0.wire(digest, max.min(TINY))
    }
    fn stage(&mut self, digest: &[u8; 32], wire: &[u8]) -> Result<(), Unavailable> {
        self.0.stage(digest, wire)
    }
    fn replace(&mut self, expected: &store::Slot, next: &store::Slot) -> Result<(), Unavailable> {
        self.0.replace(expected, next)
    }
}

fn sha(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }

fn pin(name: &str) -> [u8; 32] {
    let text = std::env::var(name).expect("trusted runner must retain this digest independently");
    assert_eq!(text.len(), 64);
    assert!(text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    let mut value = [0; 32];
    hex::decode_to_slice(text, &mut value).expect("exact lower-case SHA-256");
    value
}

fn run_phase(
    name: &str,
    pins: &[&str],
    run: impl FnOnce(&Path, Fence<'_>, &Ed25519KeyPair, &PublisherPolicy<'_>),
) {
    assert_eq!(std::env::var_os(PHASE).as_deref(), Some(OsStr::new(name)),
        "only the dedicated runner may select this phase");
    for name in [A_WIRE, B_WIRE, PRIOR] {
        assert_eq!(std::env::var_os(name).is_some(), pins.contains(&name), "unexpected phase pin {name}");
    }
    let (root, _held) = runner_root().expect("preprovision exact empty/custodied test root");
    let lease = FileLease::acquire(&root).expect("sole held Win64 fixture writer");
    let key = Ed25519KeyPair::from_seed_unchecked(&[92; 32]).unwrap();
    let publisher = PublisherPolicy::new(key.public_key().as_ref().try_into().unwrap(),
        "game", "stable", ArchiveTarget::App).unwrap();
    run(&root, Fence(lease), &key, &publisher);
}

fn protection<'a>(publisher: &'a PublisherPolicy<'a>) -> Protection<'a> {
    Protection {
        transport: SnapshotTransport::Encrypted(
            EncryptedPublisherPolicy::new(publisher, &ROOT_KEY, RECIPIENT, EPOCH).unwrap(),
        ),
        host_capabilities: BTreeSet::new(),
    }
}

fn seal(key: &Ed25519KeyPair, publisher: &PublisherPolicy<'_>, n: u64, source: &str) -> Vec<u8> {
    let policy = EncryptedPublisherPolicy::new(publisher, &ROOT_KEY, RECIPIENT, EPOCH).unwrap();
    let wire = seal_publisher_snapshot(&signed(key, n, &package(source)), &policy).unwrap();
    assert!(wire.len() <= TINY, "tiny sealed artifact bound");
    wire
}

fn ledger(root: &Path, fence: &mut Fence<'_>, objects: &[[u8; 32]]) {
    assert!(fence.0.writer_is_empty().unwrap());
    let mut expected = vec!["current".to_owned(), "writer".to_owned()];
    expected.extend(objects.iter().map(|digest| hex::encode(digest)));
    expected.sort_unstable();
    let mut names = fs::read_dir(root).unwrap().take(expected.len() + 1)
        .map(|entry| entry.unwrap().file_name().into_string().expect("literal fixture name"))
        .collect::<Vec<_>>();
    names.sort_unstable();
    assert_eq!(names, expected, "do not adopt unexpected artifacts");
    for digest in objects {
        let checked = fence.0.wire(digest, TINY).ok().expect("exact bounded on-disk ciphertext");
        assert_eq!(&sha(&checked), digest);
    }
}

fn expect_app(protection: &Protection<'_>, wire: &[u8], sequence: u64, source: &str) {
    protection.with_checked(wire, |checked, _| {
        assert_eq!(checked.release_sequence, sequence);
        assert_eq!(checked.image, sha(&package(source)));
        Ok(())
    }).unwrap();
}

fn receipt(owner: &mut DurableIdle<'_, BufferHost, Fence<'_>>,
    wire: [u8; 32], source: &str, sequence: u64) -> [u8; 32] {
    assert_eq!(owner.active.inner(), sha(&package(source)));
    assert_eq!(owner.active.sequence().get(), sequence);
    assert_eq!(owner.vm.protected_sequence, Some(owner.active.sequence()));
    assert_eq!(owner.vm.installed_archive_image, Some(owner.active.inner()));
    assert!(owner.vm.host().out.is_empty());
    assert!(owner.vm.host().err.is_empty());
    let active = owner.active.slot();
    assert!(owner.fence.0.slot().ok().as_ref() == Some(&active));
    let store::Slot::Enrolled(record) = active else { panic!("not enrolled") };
    assert_eq!(&record[80..], &wire[..]);
    sha(&record)
}

fn marker(phase: &str, seq: u64, record: [u8; 32], inner: [u8; 32], wire: [u8; 32]) {
    println!("WANG_ENCRYPTED_APP_PHASE {phase} pid={} seq={seq} record_sha256={} inner_sha256={} wire_sha256={}",
        std::process::id(), hex::encode(record), hex::encode(inner), hex::encode(wire));
}

#[test]
#[ignore = "dedicated exact selector: provision test ciphertext with no activation"]
fn phase_0_provision_a41() {
    run_phase("provision-a41", &[], |root, mut fence, key, publisher| {
        ledger(root, &mut fence, &[]);
        assert!(fence.0.slot().ok() == Some(store::Slot::Fresh));
        let wire = seal(key, publisher, 41, A);
        expect_app(&protection(publisher), &wire, 41, A);
        let digest = sha(&wire);
        fence.0.stage(&digest, &wire).ok().expect("publish only immutable bootstrap ciphertext");
        ledger(root, &mut fence, &[digest]);
        assert!(fence.0.slot().ok() == Some(store::Slot::Fresh));
        println!("WANG_ENCRYPTED_APP_BOOTSTRAP provision-a41 pid={} seq=41 inner_sha256={} wire_sha256={} bytes={}",
            std::process::id(), hex::encode(sha(&package(A))), hex::encode(digest), wire.len());
    });
}

#[test]
#[ignore = "dedicated exact selector: install only independently pinned provisioned App A"]
fn phase_1_install_a41() {
    run_phase("install-a41", &[A_WIRE], |root, mut fence, _key, publisher| {
        let a = pin(A_WIRE);
        ledger(root, &mut fence, &[a]);
        assert!(fence.0.slot().ok() == Some(store::Slot::Fresh));
        let wire = fence.0.wire(&a, TINY).ok().unwrap();
        let protection = protection(publisher);
        expect_app(&protection, &wire, 41, A);
        let mut app = DurableIdle::start(BufferHost::new(), protection, fence,
            TrustedStart::Fresh { wire: &wire, expected_wire_sha256: a }).unwrap();
        let record = receipt(&mut app, a, A, 41);
        ledger(root, &mut app.fence, &[a]);
        marker("install-a41", 41, record, app.active.inner(), a);
    });
}

#[test]
#[ignore = "dedicated exact selector: independently reopen pinned A and apply checked B"]
fn phase_2_reopen_a41_apply_b42() {
    run_phase("reopen-a41-apply-b42", &[A_WIRE, PRIOR], |root, mut fence, key, publisher| {
        let a = pin(A_WIRE);
        let prior = pin(PRIOR);
        ledger(root, &mut fence, &[a]);
        let a_wire = fence.0.wire(&a, TINY).ok().unwrap();
        let protection = protection(publisher);
        let mut app = DurableIdle::start(BufferHost::new(), protection, fence,
            TrustedStart::Enrolled { expected_record_sha256: prior }).unwrap();
        assert_eq!(receipt(&mut app, a, A, 41), prior);
        assert!(matches!(app.activate(&a_wire), Err(Failure::Order)));

        let b_wire = seal(key, publisher, 42, B);
        let b = sha(&b_wire);
        assert_ne!(sha(&package(A)), sha(&package(B)));
        let mut corrupt = b_wire.clone();
        *corrupt.last_mut().unwrap() ^= 1;
        assert!(matches!(app.activate(&corrupt), Err(Failure::Offer(ProtectedArchiveError::Encrypted(
            EncryptedPublisherError::Authentication)))));
        assert_eq!(receipt(&mut app, a, A, 41), prior);
        ledger(root, &mut app.fence, &[a]); // neither refusal wrote or staged a new object

        assert_eq!(app.activate(&b_wire).unwrap(), Applied::Reloaded);
        let record = receipt(&mut app, b, B, 42);
        assert_ne!(record, prior);
        ledger(root, &mut app.fence, &[a, b]);
        marker("reopen-a41-apply-b42", 42, record, app.active.inner(), b);
    });
}

#[test]
#[ignore = "dedicated exact selector: read-only independently pinned B reopen"]
fn phase_3_reopen_b42() {
    run_phase("reopen-b42", &[A_WIRE, B_WIRE, PRIOR], |root, mut fence, _key, publisher| {
        let a = pin(A_WIRE);
        let b = pin(B_WIRE);
        let prior = pin(PRIOR);
        ledger(root, &mut fence, &[a, b]);
        let a_wire = fence.0.wire(&a, TINY).ok().unwrap();
        let b_wire = fence.0.wire(&b, TINY).ok().unwrap();
        let mut app = DurableIdle::start(BufferHost::new(), protection(publisher), fence,
            TrustedStart::Enrolled { expected_record_sha256: prior }).unwrap();
        assert_eq!(receipt(&mut app, b, B, 42), prior);
        assert!(matches!(app.activate(&a_wire), Err(Failure::Order)));
        assert!(matches!(app.activate(&b_wire), Err(Failure::Order)));
        assert_eq!(receipt(&mut app, b, B, 42), prior);
        ledger(root, &mut app.fence, &[a, b]);
        marker("reopen-b42", 42, prior, app.active.inner(), b);
    });
}
