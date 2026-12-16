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
