//! An explicit Win64 Rust client owner for signed App archive snapshots.
//! This is not the ordinary VM, host plugin runner, or file watcher.

use super::*;
use crate::wanglib::{
    open_bytes_for_consumer,
    publisher::{verify_publisher_snapshot, PublisherError, PublisherPolicy},
    ArchiveConsumer, ArchiveTarget,
};
use sha2::{Digest, Sha256};
use std::sync::Weak;

#[derive(Debug)]
pub enum ProtectedArchiveError {
    NotAppTarget,
    Publisher(PublisherError),
    Archive(String),
    CapabilityDenied(String),
    Initialization(LoadFailure),
    OwnerGone,
    MailboxUnavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtectedOffer {
    Queued { release_sequence: u64 },
    PendingOccupied,
}

struct Protection<'a> {
    publisher: PublisherPolicy<'a>,
    host_capabilities: BTreeSet<String>,
}

struct CheckedApp {
    program: Arc<CheckedProject>,
    ceiling: BTreeSet<String>,
    image: [u8; 32],
    release_sequence: u64,
}

impl Protection<'_> {
    fn check(&self, snapshot: &[u8]) -> Result<CheckedApp, ProtectedArchiveError> {
        use ProtectedArchiveError::*;
        // Verification and ordinary recheck use the same immutable borrow.
        // No observer/mutation state is reachable from this operation.
        let verified = verify_publisher_snapshot(snapshot, &self.publisher).map_err(Publisher)?;
        let payload = verified.payload();
        let package = open_bytes_for_consumer(payload, ArchiveConsumer::Exact(verified.target()))
            .map_err(Archive)?;
        // The ordinary open has already checked baked permissions; apply the
        // caller's narrower maximum separately, never by replacing the baked policy.
        let mut ceiling = self.host_capabilities.clone();
        if let Some(baked) = package.runtime_capability_ceiling() {
            ceiling.retain(|module| baked.contains(module));
        }
        for module in package.required.iter().map(String::as_str)
            .chain(package.program.referenced_capabilities())
        {
            if !ceiling.contains(module) {
                return Err(CapabilityDenied(module.to_owned()));
            }
        }
        Ok(CheckedApp {
            program: package.program,
            ceiling,
            image: Sha256::digest(payload).into(),
            release_sequence: verified.release_sequence(),
        })
    }
}

/// The only mutation entry while this protected VM is live. No unsigned
/// candidate API, raw reload slot, path, or file watcher is exposed.
#[derive(Clone)]
pub struct ProtectedArchiveOffers<'a> {
    protection: Arc<Protection<'a>>,
    slot: Weak<Mutex<Option<PendingReload>>>,
}

impl ProtectedArchiveOffers<'_> {
    /// Verify, recheck, then offer. The first queued checked candidate wins;
    /// even another authentic image cannot replace it before consumption.
    /// Queued is not installed: the VM still controls safe-point admission,
    /// narrowing, initializer commit/rollback and worker retirement.
    /// No ordering or antirollback is inferred from a release sequence.
    pub fn offer(&self, snapshot: &[u8]) -> Result<ProtectedOffer, ProtectedArchiveError> {
        use ProtectedArchiveError::*;
        let checked = self.protection.check(snapshot)?;
        let slot = self.slot.upgrade().ok_or(OwnerGone)?;
        let mut pending = slot.lock().map_err(|_| MailboxUnavailable)?;
        if pending.is_some() {
            return Ok(ProtectedOffer::PendingOccupied);
        }
        *pending = Some(PendingReload {
            program: checked.program,
            policy: ReloadPolicy::Archive(Some(checked.ceiling)),
            commit_notice: None,
            archive_image: Some(checked.image),
        });
        Ok(ProtectedOffer::Queued { release_sequence: checked.release_sequence })
    }
}

/// Own a fresh App VM without exposing its ordinary loaders or reload slot.
/// Callers provide already bounded bytes and trusted separate key/policy.
/// To finish the owned worker boundary, call [Self::finish_owned_workers].
pub struct ProtectedOwnedArchive<'a, H: Host> {
    vm: Vm<H>,
    protection: Arc<Protection<'a>>,
}

impl<'a, H: Host> ProtectedOwnedArchive<'a, H> {
    pub fn open(
        host: H,
        key: [u8; 32],
        product: &'a str,
        channel: &'a str,
        target: ArchiveTarget,
        host_capabilities: BTreeSet<String>,
        snapshot: &[u8],
    ) -> Result<Self, ProtectedArchiveError> {
        use ProtectedArchiveError::*;
        if target != ArchiveTarget::App {
            return Err(NotAppTarget);
        }
        let publisher = PublisherPolicy::new(key, product, channel, target).map_err(Publisher)?;
        let protection = Arc::new(Protection { publisher, host_capabilities });
        let checked = protection.check(snapshot)?;
        let mut vm = Vm::new(host);
        vm.load_for_owned_archive_with_image(
            checked.program, ReloadPolicy::Archive(Some(checked.ceiling)), Some(checked.image),
        ).map_err(Initialization)?;
        Ok(Self { vm, protection })
    }

    pub fn offers(&self) -> ProtectedArchiveOffers<'a> {
        ProtectedArchiveOffers {
            protection: Arc::clone(&self.protection),
            slot: Arc::downgrade(&self.vm.reload_slot),
        }
    }

    /// Run only the protected App root. Do not expose raw VM access to hosts.
    pub fn run(&mut self) -> Result<i32, Vec<Diagnostic>> { self.vm.run() }

    pub fn finish_owned_workers(self) -> Option<OwnedWorkerShutdown> {
        self.vm.finish_owned_workers()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{driver::{build_sources, Build}, host::BufferHost, wanglib};
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn archive(source: &str, target: ArchiveTarget) -> Vec<u8> {
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let build = Build::from_checked(project, ".".into(), "client-fixture", "1");
        wanglib::encode_for(&build, target.tag()).unwrap()
    }

    fn authored(key: &Ed25519KeyPair, channel: &str, sequence: u64, payload: &[u8]) -> Vec<u8> {
        let mut bytes = b"WANG.publisher.snapshot\0".to_vec();
        bytes.extend_from_slice(&[1, 11, channel.len() as u8, 3]);
        bytes.extend_from_slice(&sequence.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(b"game-client");
        bytes.extend_from_slice(channel.as_bytes());
        bytes.extend_from_slice(b"app");
        bytes.extend_from_slice(payload);
        let signature = key.sign(&bytes);
        bytes.extend_from_slice(signature.as_ref());
        bytes
    }

    #[test]
    fn protected_app_authenticates_cold_and_refuses_invalid_supersession() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[23; 32]).unwrap();
        let public: [u8; 32] = key.public_key().as_ref().try_into().unwrap();
        let open = |target, capabilities, bytes: &[u8]| ProtectedOwnedArchive::open(
            BufferHost::new(), public, "game-client", "stable", target, capabilities, bytes,
        );
        let allowed = BTreeSet::from(["Io".to_owned()]);
        let initial = archive(
            "hot var visits: int = 10; fn main() { visits += 1; Io.Println(visits); }",
            ArchiveTarget::App,
        );
        let valid = authored(&key, "stable", 3, &initial);
        let wrong_audience = authored(&key, "beta", 4, &initial);
        assert!(matches!(open(ArchiveTarget::App, allowed.clone(), &wrong_audience),
            Err(ProtectedArchiveError::Publisher(PublisherError::WrongAudience))));
        assert!(matches!(open(ArchiveTarget::App, allowed.clone(), &initial),
            Err(ProtectedArchiveError::Publisher(PublisherError::Framing))));
        assert!(matches!(open(ArchiveTarget::Server, allowed.clone(), &valid),
            Err(ProtectedArchiveError::NotAppTarget)));
        assert!(matches!(open(ArchiveTarget::App, BTreeSet::new(), &valid),
            Err(ProtectedArchiveError::CapabilityDenied(name)) if name == "Io"));
        let cross_target = archive("fn main() {}", ArchiveTarget::Server);
        assert!(matches!(open(ArchiveTarget::App, allowed.clone(), &authored(&key, "stable", 4, &cross_target)),
            Err(ProtectedArchiveError::Archive(message)) if message.contains("E_ARCHIVE_TARGET")));

        let mut owner = open(ArchiveTarget::App, allowed, &valid).unwrap();
        assert_eq!(owner.run().unwrap(), 0);
        assert_eq!(owner.vm.host().take_out(), "11\n");
        let offers = owner.offers();
        let next = archive(
            "hot var visits: int = 999; fn main() { visits += 10; Io.Println(visits); }",
            ArchiveTarget::App,
        );
        let queued = authored(&key, "stable", 2, &next); // No antirollback policy.
        assert_eq!(offers.offer(&queued).unwrap(), ProtectedOffer::Queued { release_sequence: 2 });
        assert!(matches!(offers.offer(&wrong_audience),
            Err(ProtectedArchiveError::Publisher(PublisherError::WrongAudience))));
        let mut tampered = queued;
        *tampered.last_mut().unwrap() ^= 1;
        assert!(matches!(offers.offer(&tampered),
            Err(ProtectedArchiveError::Publisher(PublisherError::BadSignature))));
        assert_eq!(offers.offer(&valid).unwrap(), ProtectedOffer::PendingOccupied);
        let image: [u8; 32] = Sha256::digest(&next).into();
        assert_eq!(owner.vm.reload_slot.lock().unwrap().as_ref().unwrap().archive_image, Some(image));
        assert_eq!(owner.run().unwrap(), 0);
        assert_eq!(owner.vm.host().take_out(), "21\n");
        assert_eq!(owner.vm.host().take_err(), "");
        assert_eq!(owner.vm.installed_archive_image, Some(image));
        assert_eq!(owner.vm.reload_count, 1);
        assert!(owner.finish_owned_workers().is_some());
        assert!(matches!(offers.offer(&valid), Err(ProtectedArchiveError::OwnerGone)));
    }
}
