#![cfg(all(feature = "publisher-archives", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use ring::signature::{Ed25519KeyPair, KeyPair};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, BTreeSet}, io::Write};
use wang_core::{
    BufferHost,
    driver::{build_sources, Build},
    interp::trusted_activation::{
        Activation, ActivationOwner, ActivationTransaction, AuthoritativeSlot, Config,
        DeploymentBinding, Error, ProtectedApp, ProviderUnavailable as Unavailable, StoredRecord,
        TrustedActivationProvider, Verifier,
    },
    wanglib::{ArchiveTarget, encode_for, publisher::PublisherPolicy},
};

// In-memory contract fixture, not a secure provider or a directory backend.
struct Provider {
    binding: DeploymentBinding,
    slot: AuthoritativeSlot,
    objects: BTreeMap<[u8; 32], Vec<u8>>,
    compares: usize,
    lost_ack: bool,
    unobservable_after_compare: bool,
    unavailable: bool,
}

struct Owner<'p>(&'p mut Provider);
struct Tx<'t>(&'t mut Provider);

impl TrustedActivationProvider for Provider {
    fn acquire<'p>(&'p mut self, binding: DeploymentBinding) -> Result<Box<dyn ActivationOwner + 'p>, Unavailable> {
        if self.binding != binding || self.unavailable { return Err(Unavailable); }
        Ok(Box::new(Owner(self)))
    }
}

impl ActivationOwner for Owner<'_> {
    fn transaction(&mut self) -> Result<Box<dyn ActivationTransaction + '_>, Unavailable> {
        Ok(Box::new(Tx(&mut *self.0)))
    }
}

impl ActivationTransaction for Tx<'_> {
    fn slot(&mut self) -> Result<AuthoritativeSlot, Unavailable> {
        if self.0.unavailable { Err(Unavailable) } else { Ok(self.0.slot.clone()) }
    }

    fn read_wire(&mut self, digest: &[u8; 32], max: usize, out: &mut dyn Write) -> Result<(), Unavailable> {
        let wire = self.0.objects.get(digest).filter(|wire| wire.len() <= max).ok_or(Unavailable)?;
        out.write_all(wire).map_err(|_| Unavailable)
    }

    fn stage_wire(&mut self, digest: &[u8; 32], wire: &[u8]) -> Result<(), Unavailable> {
        let stored = self.0.objects.entry(*digest).or_insert_with(|| wire.to_vec());
        if stored.as_slice() == wire { Ok(()) } else { Err(Unavailable) }
    }

    fn replace(&mut self, exact: &AuthoritativeSlot, next: &StoredRecord) -> Result<(), Unavailable> {
        if &self.0.slot != exact { return Err(Unavailable); }
        self.0.compares += 1;
        self.0.slot = AuthoritativeSlot::Enrolled(next.clone());
        if self.0.unobservable_after_compare { self.0.unavailable = true; }
        if self.0.lost_ack || self.0.unavailable { Err(Unavailable) } else { Ok(()) }
    }
}

fn sign(key: &Ed25519KeyPair, sequence: u64, payload: &[u8]) -> Vec<u8> {
    let mut wire = b"WANG.publisher.snapshot\0".to_vec();
    wire.extend_from_slice(&[1, 4, 6, 3]);
    wire.extend_from_slice(&sequence.to_le_bytes());
    wire.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    wire.extend_from_slice(b"gamestableapp");
    wire.extend_from_slice(payload);
    let signature = key.sign(&wire);
    wire.extend_from_slice(signature.as_ref());
    wire
}

#[test]
fn finite_release_producer_and_explicit_consumer_agree() {
    use std::num::NonZeroU64;
    use wang_core::{
        interp::trusted_activation::{
            prepare_finite_app_release, FiniteProtectedSession, FiniteReleaseProtection,
            PrepareFiniteReleaseError, FINITE_WIRE_LIMIT,
        },
        wanglib::publisher::{encrypted::EncryptedPublisherPolicy, PublisherError},
    };

    let key = Ed25519KeyPair::from_seed_unchecked(&[124; 32]).unwrap();
    let wrong_key = Ed25519KeyPair::from_seed_unchecked(&[126; 32]).unwrap();
    let public = key.public_key().as_ref().try_into().unwrap();
    let policy = || PublisherPolicy::new(public, "test-game", "stable", ArchiveTarget::App).unwrap();
    let signed = policy();
    let secret = [121; 32]; // Test-only symmetric credential.
    let recipient = [122; 16];
    let encrypted = EncryptedPublisherPolicy::new(&signed, &secret, recipient, 3).unwrap();
    let encryption = || EncryptedPublisherPolicy::new(&signed, &secret, recipient, 3).unwrap();
    let signer = |message: &[u8]| Some(key.sign(message).as_ref().try_into().unwrap());
    let reject_signing = |_: &[u8]| panic!("ineligible input must not reach the signer");
    let ordinal = |n| NonZeroU64::new(n).unwrap();

    let archive = |source: &str, target| {
        let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        encode_for(&Build::from_checked(program, ".".into(), "test-game", "1"), target).unwrap()
    };
    let a_source = "hot var score: int32 = 40; fn main() -> int32 { score += 2; return score; }";
    let b_source = "hot var score: int32 = 900; fn main() -> int32 { score += 5; return score; }";
    let a = archive(a_source, "app");
    let b = archive(b_source, "app");
    let wrong_target = archive(a_source, "server");
    let wrong_shape = archive("fn main() -> int32 { return 42; }", "app");

    // A valid verifier for a different target does not authorize App output.
    let server = PublisherPolicy::new(public, "test-game", "stable", ArchiveTarget::Server).unwrap();
    assert!(matches!(prepare_finite_app_release(&a, ordinal(1),
        FiniteReleaseProtection::Signed(&server), reject_signing), Err(PrepareFiniteReleaseError::NotApp)));
    assert!(matches!(prepare_finite_app_release(&wrong_target, ordinal(1),
        FiniteReleaseProtection::Signed(&signed), reject_signing), Err(PrepareFiniteReleaseError::Archive(_))));
    assert!(matches!(prepare_finite_app_release(&wrong_shape, ordinal(1),
        FiniteReleaseProtection::Signed(&signed), reject_signing), Err(PrepareFiniteReleaseError::Ineligible)));
    assert!(matches!(prepare_finite_app_release(&[0; FINITE_WIRE_LIMIT], ordinal(1),
        FiniteReleaseProtection::Encrypted(&encrypted), reject_signing), Err(PrepareFiniteReleaseError::Size)));
    assert!(matches!(prepare_finite_app_release(&a, ordinal(1),
        FiniteReleaseProtection::Signed(&signed), |_| None), Err(PrepareFiniteReleaseError::SignerUnavailable)));
    assert!(matches!(prepare_finite_app_release(&a, ordinal(1),
        FiniteReleaseProtection::Signed(&signed), |message| Some(wrong_key.sign(message).as_ref().try_into().unwrap())),
        Err(PrepareFiniteReleaseError::Signature(PublisherError::BadSignature))));
    assert!(matches!(prepare_finite_app_release(&a, ordinal(1),
        FiniteReleaseProtection::Encrypted(&encrypted), |message| Some(wrong_key.sign(message).as_ref().try_into().unwrap())),
        Err(PrepareFiniteReleaseError::Encryption(_))));

    for protected in [false, true] {
        let mode = || if protected { FiniteReleaseProtection::Encrypted(&encrypted) }
            else { FiniteReleaseProtection::Signed(&signed) };
        let first = prepare_finite_app_release(&a, ordinal(41), mode(), signer).unwrap();
        let next = prepare_finite_app_release(&b, ordinal(42), mode(), signer).unwrap();
        assert!(first.len() + next.len() < 8 * 1024);
        let config = || Config {
            profile: [125; 32],
            verifier: if protected {
                Verifier::Encrypted { policy: encryption(), credential_id: [123; 32] }
            } else { Verifier::Signed(policy()) },
            max_capabilities: BTreeSet::new(),
        };
        let mut service = Provider {
            binding: config().deployment_binding().unwrap(),
            slot: AuthoritativeSlot::Fresh { bootstrap_wire_sha256: Sha256::digest(&first).into() },
            objects: BTreeMap::new(), compares: 0, lost_ack: false,
            unobservable_after_compare: false, unavailable: false,
        };
        {
            let mut app = FiniteProtectedSession::open(config(), &mut service, Some(&first)).unwrap();
            assert_eq!(app.run_committed().unwrap(), 42);
            assert_eq!(app.activate_idle(&next).unwrap(), Activation::Reloaded);
            assert_eq!(app.run_committed().unwrap(), 47);
            assert!(matches!(app.activate_idle(&first), Err(Error::ReleaseOrder)));
        }
        assert_eq!(service.compares, 2);
        let mut reopened = FiniteProtectedSession::open(config(), &mut service, None).unwrap();
        assert_eq!(reopened.run_committed().unwrap(), 905);
    }
}

#[test]
fn signed_app_frames_keep_live_state_under_same_owner_and_reopen_cold() {
    use std::num::NonZeroU64;
    use wang_core::interp::trusted_activation::{
        prepare_signed_frame_app_release, SignedFrameSession,
    };
    const A: &str = "hot var score: int32 = 40;
        fn main() -> int32 { score += 2; return score; }
        fn frame() -> int32 { score += 3; return score; }";
    const B: &str = "hot var score: int32 = 900;
        fn main() -> int32 { score += 5; return score; }
        fn frame() -> int32 { score += 7; return score; }";
    let key = Ed25519KeyPair::from_seed_unchecked(&[108; 32]).unwrap();
    let public = key.public_key().as_ref().try_into().unwrap();
    let policy = || PublisherPolicy::new(public, "test-game", "frame-pilot", ArchiveTarget::App).unwrap();
    let profile = [109; 32];
    let signed = |source: &str, sequence| {
        let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let app = encode_for(&Build::from_checked(program, ".".into(), "test-game", "1"), "app").unwrap();
        prepare_signed_frame_app_release(&app, NonZeroU64::new(sequence).unwrap(), &policy(),
            |message| Some(key.sign(message).as_ref().try_into().unwrap())).unwrap()
    };
    let a41 = signed(A, 41);
    let b42 = signed(B, 42);
    // Valid publisher signature and frame shape, but a different hot slot.
    let wrong43 = signed(&B.replace("score", "other"), 43);
    let mut tampered = b42.clone();
    *tampered.last_mut().unwrap() ^= 1;
    assert!(a41.len() + b42.len() + wrong43.len() + tampered.len() < 8 * 1024);
    let hash = |bytes: &[u8]| -> [u8; 32] { Sha256::digest(bytes).into() };
    let binding = DeploymentBinding::for_signed_frame_app(profile, &policy()).unwrap();
    assert_ne!(binding, DeploymentBinding::for_finite_signed_app(profile, &policy()).unwrap());
    let mut service = Provider {
        binding,
        slot: AuthoritativeSlot::Fresh { bootstrap_wire_sha256: hash(&a41) },
        objects: BTreeMap::new(),
        compares: 0,
        lost_ack: true,
        unobservable_after_compare: false,
        unavailable: false,
    };
    {
        let mut app = SignedFrameSession::open(profile, policy(), &mut service, Some(&a41)).unwrap();
        let a = app.committed_stamp().unwrap();
        assert_eq!(a.sequence.get(), 41);
        assert!(matches!(app.frame(a), Err(Error::InvalidStart)));
        assert_eq!(app.run_main().unwrap(), 42);
        assert_eq!(app.frame(a).unwrap(), 45);
        assert_eq!(app.frame(a).unwrap(), 48);
        assert_eq!(app.activate_idle(a, &b42).unwrap(), Activation::Reloaded);
        let b = app.committed_stamp().unwrap();
        assert_eq!(b.sequence.get(), 42);
        assert_eq!(app.frame(b).unwrap(), 55);
        assert!(matches!(app.frame(a), Err(Error::ReleaseOrder)));
        assert!(matches!(app.run_main(), Err(Error::ReleaseOrder)));
        assert!(matches!(app.activate_idle(b, &a41), Err(Error::ReleaseOrder)));
        assert!(matches!(app.activate_idle(b, &tampered), Err(Error::InvalidOffer(_))));
        assert!(matches!(app.activate_idle(b, &wrong43),
            Err(Error::Initialization(wang_core::interp::LoadFailure::Preflight(diags)))
                if diags[0].code.as_deref() == Some("E_PROTECTED_SIGNED_FRAME")));
        assert_eq!(app.committed_stamp().unwrap(), b);
        assert_eq!(app.frame(b).unwrap(), 62);
    }
    assert_eq!(service.compares, 2);
    assert_eq!(service.objects.len(), 2);
    assert_eq!(service.objects.get(&hash(&a41)), Some(&a41));
    assert_eq!(service.objects.get(&hash(&b42)), Some(&b42));
    let installed = service.slot.clone();
    let AuthoritativeSlot::Enrolled(record) = &installed else { panic!("expected B record") };
    assert_eq!(&record.bytes()[40..48], &42u64.to_le_bytes());
    assert_eq!(&record.bytes()[80..], hash(&b42).as_slice());
    {
        let mut reopened = SignedFrameSession::open(profile, policy(), &mut service, None).unwrap();
        let b = reopened.committed_stamp().unwrap();
        assert_eq!(b.sequence.get(), 42);
        assert!(matches!(reopened.frame(b), Err(Error::InvalidStart)));
        assert_eq!(reopened.run_main().unwrap(), 905);
        assert_eq!(reopened.frame(b).unwrap(), 912);
    }
    assert_eq!(service.slot, installed);
    assert_eq!(service.compares, 2);
}

#[test]
fn finite_encrypted_prior_image_reissue_keeps_live_state() {
    use std::num::NonZeroU64;
    use wang_core::{
        interp::trusted_activation::{
            prepare_finite_app_release, FiniteProtectedSession, FiniteReleaseProtection,
        },
        wanglib::publisher::encrypted::EncryptedPublisherPolicy,
    };

    const A: &str = "hot var score: int32 = 40; fn main() -> int32 { score += 2; return score; }";
    const B: &str = "hot var score: int32 = 900; fn main() -> int32 { score += 5; return score; }";
    let archive = |source: &str| {
        let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        encode_for(&Build::from_checked(program, ".".into(), "test-game", "1"), "app").unwrap()
    };
    let a = archive(A);
    let b = archive(B);
    let hash = |bytes: &[u8]| -> [u8; 32] { Sha256::digest(bytes).into() };
    let a_inner = hash(&a);
    let b_inner = hash(&b);
    assert_ne!(a_inner, b_inner);

    let key = Ed25519KeyPair::from_seed_unchecked(&[91; 32]).unwrap();
    let public = key.public_key().as_ref().try_into().unwrap();
    let policy = PublisherPolicy::new(public, "test-game", "stable", ArchiveTarget::App).unwrap();
    let secret = [92; 32];
    let recipient = [93; 16];
    let encryption = || EncryptedPublisherPolicy::new(&policy, &secret, recipient, 3).unwrap();
    let protect = encryption();
    let wire = |payload: &[u8], sequence: u64| {
        prepare_finite_app_release(payload, NonZeroU64::new(sequence).unwrap(),
            FiniteReleaseProtection::Encrypted(&protect),
            |message| Some(key.sign(message).as_ref().try_into().unwrap())).unwrap()
    };
    let a41 = wire(&a, 41);
    let b42 = wire(&b, 42);
    // Re-sign the same exact inner archive as A41; never replay its old envelope.
    let a43 = wire(&a, 43);
    assert!(a41.len() + b42.len() + a43.len() <= 8 * 1024);
    let wires = [hash(&a41), hash(&b42), hash(&a43)];
    assert!(wires[0] != wires[1] && wires[0] != wires[2] && wires[1] != wires[2]);

    let config = || Config {
        profile: [94; 32],
        verifier: Verifier::Encrypted { policy: encryption(), credential_id: [95; 32] },
        max_capabilities: BTreeSet::new(),
    };
    let mut service = Provider {
        binding: config().deployment_binding().unwrap(),
        slot: AuthoritativeSlot::Fresh { bootstrap_wire_sha256: wires[0] },
        objects: BTreeMap::new(), compares: 0, lost_ack: false,
        unobservable_after_compare: false, unavailable: false,
    };
    {
        let mut app = FiniteProtectedSession::open(config(), &mut service, Some(&a41)).unwrap();
        let stamp = app.committed_stamp().unwrap();
        assert_eq!((stamp.sequence.get(), stamp.inner_sha256), (41, a_inner));
        assert_eq!(app.run_committed().unwrap(), 42);

        assert_eq!(app.activate_idle(&b42).unwrap(), Activation::Reloaded);
        let stamp = app.committed_stamp().unwrap();
        assert_eq!((stamp.sequence.get(), stamp.inner_sha256), (42, b_inner));
        assert_eq!(app.run_committed().unwrap(), 47);

        assert_eq!(app.activate_idle(&a43).unwrap(), Activation::Reloaded);
        let stamp = app.committed_stamp().unwrap();
        assert_eq!((stamp.sequence.get(), stamp.inner_sha256), (43, a_inner));
        assert_eq!(app.run_committed().unwrap(), 49);
    }

    // The in-memory provider published exactly three compare-and-swaps.
    // Its retention proves byte identity, not durable storage or code reclamation.
    assert_eq!(service.compares, 3);
    let AuthoritativeSlot::Enrolled(record) = &service.slot else { panic!("expected enrolled slot"); };
    let bytes = record.bytes();
    assert_eq!(bytes.len(), 112);
    assert_eq!(&bytes[..8], b"WANGACT\x01");
    assert_eq!(&bytes[40..48], &43u64.to_le_bytes());
    assert_eq!(&bytes[48..80], a_inner.as_slice());
    assert_eq!(&bytes[80..112], wires[2].as_slice());
    assert_eq!(service.objects.len(), 3);
    for (digest, exact) in wires.iter().zip([&a41, &b42, &a43]) {
        assert_eq!(service.objects.get(digest), Some(exact));
    }
}

#[test]
fn sdk_retains_external_borrowed_fence_and_reports_unobservable_commit() {
    let key = Ed25519KeyPair::from_seed_unchecked(&[59; 32]).unwrap();
    let public = key.public_key().as_ref().try_into().unwrap();
    let config = || Config {
        profile: [4; 32],
        verifier: Verifier::Signed(PublisherPolicy::new(public, "game", "stable", ArchiveTarget::App).unwrap()),
        max_capabilities: BTreeSet::new(),
    };
    let program = build_sources("main.wang", &[("main.wang".into(), "fn main() {}".into())]).unwrap();
    let build = Build::from_checked(program, ".".into(), "game", "1");
    let payload = encode_for(&build, "app").unwrap();
    let a = sign(&key, 41, &payload);
    let b = sign(&key, 42, &payload);
    let slot = AuthoritativeSlot::Fresh { bootstrap_wire_sha256: Sha256::digest(&a).into() };
    let mut service = Provider { binding: config().deployment_binding().unwrap(), slot,
        objects: BTreeMap::new(), compares: 0, lost_ack: true,
        unobservable_after_compare: false, unavailable: false };

    assert!(matches!(ProtectedApp::open(BufferHost::new(), config(), &mut service, None), Err(Error::InvalidStart)));
    assert_eq!(service.compares, 0);
    {
        let mut app = ProtectedApp::open(BufferHost::new(), config(), &mut service, Some(&a)).unwrap();
        assert_eq!(app.committed_stamp().unwrap().sequence.get(), 41);
        assert!(matches!(app.activate_idle(&a), Err(Error::ReleaseOrder)));
        assert_eq!(app.activate_idle(&b).unwrap(), Activation::MetadataOnly);
        assert_eq!(app.committed_stamp().unwrap().sequence.get(), 42);
    }
    assert_eq!(service.compares, 2);
    assert!(matches!(ProtectedApp::open(BufferHost::new(), config(), &mut service, Some(&a)), Err(Error::InvalidStart)));
    let mut other = config();
    other.max_capabilities.insert("Io".into());
    assert!(matches!(ProtectedApp::open(BufferHost::new(), other, &mut service, None), Err(Error::Unavailable)));

    service.unobservable_after_compare = true;
    let next = sign(&key, 43, &payload);
    {
        let mut reopened = ProtectedApp::open(BufferHost::new(), config(), &mut service, None).unwrap();
        assert_eq!(reopened.committed_stamp().unwrap().sequence.get(), 42);
        assert!(matches!(reopened.activate_idle(&next), Err(Error::Quarantined)));
        assert!(matches!(reopened.committed_stamp(), Err(Error::Quarantined)));
        assert!(matches!(reopened.activate_idle(&next), Err(Error::Quarantined)));
    }
    assert_eq!(service.compares, 3);
    assert!(matches!(ProtectedApp::open(BufferHost::new(), config(), &mut service, None), Err(Error::Unavailable)));
    assert_eq!(service.compares, 3);
}

#[test]
fn encrypted_app_bootstrap_and_idle_update_use_exact_recipient_and_provider_wire() {
    use std::{cell::RefCell, rc::Rc};
    use wang_core::{
        Host, interp::ProtectedArchiveError,
        wanglib::publisher::encrypted::{seal_publisher_snapshot, EncryptedPublisherError, EncryptedPublisherPolicy},
    };

    struct CheckedOutput(Rc<RefCell<String>>);
    impl Host for CheckedOutput {
        fn print(&mut self, text: &str) { self.0.borrow_mut().push_str(text); }
        fn eprint(&mut self, _: &str) { panic!("unexpected stderr from encrypted fixture"); }
        fn now_ms(&mut self) -> i64 { 0 }
    }

    // Fixed test keys and provisioned scope only; sealing still uses the
    // production AEAD and its fresh OS salt, never a replayed test nonce.
    const ROOT: [u8; 32] = [71; 32];
    const OTHER_ROOT: [u8; 32] = [72; 32];
    const RECIPIENT: [u8; 16] = [73; 16];
    const EPOCH: u32 = 5;
    const CREDENTIAL: [u8; 32] = [74; 32];
    let key = Ed25519KeyPair::from_seed_unchecked(&[70; 32]).unwrap();
    let publisher = PublisherPolicy::new(key.public_key().as_ref().try_into().unwrap(),
        "game", "stable", ArchiveTarget::App).unwrap();
    let config = |recipient, epoch, credential_id| Config {
        profile: [76; 32],
        verifier: Verifier::Encrypted {
            policy: EncryptedPublisherPolicy::new(&publisher, &ROOT, recipient, epoch).unwrap(),
            credential_id,
        },
        max_capabilities: BTreeSet::from(["Io".into()]),
    };
    let selected = || config(RECIPIENT, EPOCH, CREDENTIAL);
    let package = |source: &str| {
        let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let mut build = Build::from_checked(program, ".".into(), "game", "1");
        build.allowed_modules = Some(BTreeSet::from(["Io".to_owned()]));
        encode_for(&build, "app").unwrap()
    };
    let a_payload = package("hot var hp: int32 = 100; fn main() {}");
    let b_payload = package(r#"hot var hp: int32 = 77;
        fn patch() -> int32 { Io.Println("encrypted update committed"); return 77; }
        let staged: int32 = patch(); fn main() {}"#);
    let a_signed = sign(&key, 41, &a_payload);
    let b_signed = sign(&key, 42, &b_payload);
    let approved = EncryptedPublisherPolicy::new(&publisher, &ROOT, RECIPIENT, EPOCH).unwrap();
    let a_wire = seal_publisher_snapshot(&a_signed, &approved).unwrap();
    let a_other_seal = seal_publisher_snapshot(&a_signed, &approved).unwrap();
    let b_wire = seal_publisher_snapshot(&b_signed, &approved).unwrap();
    let bad_key = EncryptedPublisherPolicy::new(&publisher, &OTHER_ROOT, RECIPIENT, EPOCH).unwrap();
    let other_recipient = EncryptedPublisherPolicy::new(&publisher, &ROOT, [75; 16], EPOCH).unwrap();
    let other_epoch = EncryptedPublisherPolicy::new(&publisher, &ROOT, RECIPIENT, EPOCH + 1).unwrap();
    let b_wrong_key = seal_publisher_snapshot(&b_signed, &bad_key).unwrap();
    let b_wrong_recipient = seal_publisher_snapshot(&b_signed, &other_recipient).unwrap();
    let b_wrong_epoch = seal_publisher_snapshot(&b_signed, &other_epoch).unwrap();
    let mut b_tampered = b_wire.clone();
    *b_tampered.last_mut().unwrap() ^= 1;
    assert!([&a_wire, &a_other_seal, &b_wire, &b_wrong_key, &b_wrong_recipient, &b_wrong_epoch]
        .iter().all(|wire| wire.len() <= 16 * 1024));
    assert_ne!(a_wire, a_other_seal);
    let a_hash: [u8; 32] = Sha256::digest(&a_wire).into();
    let b_hash: [u8; 32] = Sha256::digest(&b_wire).into();

    let mut provider = Provider {
        binding: selected().deployment_binding().unwrap(),
        slot: AuthoritativeSlot::Fresh { bootstrap_wire_sha256: a_hash },
        objects: BTreeMap::new(), compares: 0, lost_ack: false,
        unobservable_after_compare: false, unavailable: false,
    };
    let output = Rc::new(RefCell::new(String::new()));
    let host = || CheckedOutput(Rc::clone(&output));
    for mismatched in [
        config([75; 16], EPOCH, CREDENTIAL), config(RECIPIENT, EPOCH + 1, CREDENTIAL),
        config(RECIPIENT, EPOCH, [77; 32]),
    ] {
        assert_ne!(mismatched.deployment_binding().unwrap(), provider.binding);
        assert!(matches!(ProtectedApp::open(host(), mismatched, &mut provider, Some(&a_wire)),
            Err(Error::Unavailable)));
    }
    assert!(matches!(ProtectedApp::open(host(), selected(), &mut provider, Some(&a_other_seal)),
        Err(Error::Identity)));
    assert!(output.borrow().is_empty());
    assert_eq!(provider.compares, 0);
    assert!(provider.objects.is_empty());

    {
        let mut app = ProtectedApp::open(host(), selected(), &mut provider, Some(&a_wire)).unwrap();
        let first = app.committed_stamp().unwrap();
        assert_eq!(first.sequence.get(), 41);
        assert_eq!(first.inner_sha256, <[u8; 32]>::from(Sha256::digest(&a_payload)));
        for (wire, wanted) in [
            (&b_tampered, EncryptedPublisherError::Authentication),
            (&b_wrong_key, EncryptedPublisherError::Authentication),
            (&b_wrong_recipient, EncryptedPublisherError::WrongRecipient),
            (&b_wrong_epoch, EncryptedPublisherError::WrongRecipient),
            (&b_signed, EncryptedPublisherError::Framing),
        ] {
            assert!(matches!(app.activate_idle(wire),
                Err(Error::InvalidOffer(ProtectedArchiveError::Encrypted(actual))) if actual == wanted));
            assert_eq!(app.committed_stamp().unwrap(), first);
            assert!(output.borrow().is_empty());
        }
        assert!(matches!(app.activate_idle(&a_other_seal), Err(Error::ReleaseOrder)));
        assert_eq!(app.activate_idle(&b_wire).unwrap(), Activation::Reloaded);
        let next = app.committed_stamp().unwrap();
        assert_eq!(next.sequence.get(), 42);
        assert_eq!(next.inner_sha256, <[u8; 32]>::from(Sha256::digest(&b_payload)));
        assert_eq!(output.borrow().as_str(), "encrypted update committed\n");
    }
    assert_eq!(provider.compares, 2);
    assert_eq!(provider.objects.len(), 2);
    assert_eq!(provider.objects[&a_hash], a_wire);
    assert_eq!(provider.objects[&b_hash], b_wire);
    let AuthoritativeSlot::Enrolled(record) = provider.slot else { panic!("encrypted App not enrolled") };
    assert_eq!(&record.bytes()[80..], &b_hash[..]);
}
