//! An explicit Win64 Rust client owner for signed App archive snapshots, with a fixed transport.
//! This is not the ordinary VM, host plugin runner, or file watcher.

mod durable;
pub use durable::api as trusted_activation;

use super::*;
use crate::wanglib::{
    open_bytes_for_consumer,
    publisher::{
        encrypted::{with_open_publisher_snapshot, EncryptedPublisherError, EncryptedPublisherPolicy},
        session_order::{ApplyMode, Attempt, OrderError, ReleaseOrder, ReleaseStamp},
        verify_publisher_snapshot, PublisherError, PublisherPolicy, VerifiedPublisherSnapshot,
    },
    ArchiveConsumer, ArchiveTarget,
};
use sha2::{Digest, Sha256};
use std::sync::Weak;

#[derive(Debug)]
pub enum ProtectedArchiveError {
    NotAppTarget,
    Publisher(PublisherError),
    Encrypted(EncryptedPublisherError),
    Archive(String),
    CapabilityDenied(String),
    Initialization(LoadFailure),
    OwnerGone,
    MailboxUnavailable,
    ReleaseOrder(OrderError),
    InvalidOrderedEntry(Diagnostic),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtectedOffer {
    Queued { release_sequence: u64 },
    PendingOccupied,
}

enum SnapshotTransport<'a> {
    Signed(PublisherPolicy<'a>),
    Encrypted(EncryptedPublisherPolicy<'a>),
}

struct Protection<'a> {
    transport: SnapshotTransport<'a>,
    host_capabilities: BTreeSet<String>,
}

struct CheckedApp {
    program: Arc<CheckedProject>,
    ceiling: BTreeSet<String>,
    image: [u8; 32],
    release_sequence: u64,
}

impl Protection<'_> {
    fn with_checked<R>(
        &self,
        snapshot: &[u8],
        accept: impl FnOnce(CheckedApp, &VerifiedPublisherSnapshot<'_>) -> Result<R, ProtectedArchiveError>,
    ) -> Result<R, ProtectedArchiveError> {
        match &self.transport {
            SnapshotTransport::Signed(policy) => {
                let verified = verify_publisher_snapshot(snapshot, policy)
                    .map_err(ProtectedArchiveError::Publisher)?;
                self.admit(verified, accept)
            }
            SnapshotTransport::Encrypted(policy) =>
                with_open_publisher_snapshot(snapshot, policy, |verified| self.admit(verified, accept))
                    .map_err(ProtectedArchiveError::Encrypted)?,
        }
    }

    fn admit<R>(
        &self,
        verified: VerifiedPublisherSnapshot<'_>,
        accept: impl FnOnce(CheckedApp, &VerifiedPublisherSnapshot<'_>) -> Result<R, ProtectedArchiveError>,
    ) -> Result<R, ProtectedArchiveError> {
        let checked = self.check_verified(&verified)?;
        accept(checked, &verified)
    }

    fn check_verified(
        &self,
        verified: &VerifiedPublisherSnapshot<'_>,
    ) -> Result<CheckedApp, ProtectedArchiveError> {
        // Complete ordinary admission while borrowing the verified payload.
        Self::check_app_payload(verified.payload(), verified.target(), verified.release_sequence(),
            &self.host_capabilities)
    }

    // Shared by authenticated consumption and the explicit release producer.
    // This only checks code and policy; its result is not authentication.
    fn check_app_payload(
        payload: &[u8], target: ArchiveTarget, release_sequence: u64,
        host_capabilities: &BTreeSet<String>,
    ) -> Result<CheckedApp, ProtectedArchiveError> {
        use ProtectedArchiveError::*;
        if target != ArchiveTarget::App { return Err(NotAppTarget); }
        let package = open_bytes_for_consumer(payload, ArchiveConsumer::Exact(target)).map_err(Archive)?;
        // The ordinary open has already checked baked permissions; apply the
        // caller's narrower maximum separately, never by replacing the baked policy.
        let mut ceiling = host_capabilities.clone();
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
            release_sequence,
        })
    }
}

pub(in crate::interp) struct OrderedMailbox {
    order: ReleaseOrder,
    queued: Option<([u8; 32], Attempt)>,
}

pub(in crate::interp) struct ApplyingOffer {
    mailbox: Arc<Mutex<OrderedMailbox>>,
    attempt: Option<Attempt>,
    pub(in crate::interp) mode: ApplyMode,
}

impl ApplyingOffer {
    pub(in crate::interp) fn begin(
        mailbox: &Arc<Mutex<OrderedMailbox>>,
        image: Option<[u8; 32]>,
    ) -> Result<Self, &'static str> {
        let mut guard = mailbox.lock().map_err(|_| "ordered archive mailbox is unavailable")?;
        let Some((expected, attempt)) = guard.queued.take() else {
            return Err("ordered archive candidate has no reservation");
        };
        if image != Some(expected) {
            let _ = guard.order.abort(&attempt);
            return Err("ordered archive candidate image does not match its reservation");
        }
        match guard.order.begin(&attempt) {
            Ok(mode) => Ok(Self { mailbox: Arc::clone(mailbox), attempt: Some(attempt), mode }),
            Err(_) => {
                let _ = guard.order.abort(&attempt);
                Err("ordered archive reservation could not begin")
            }
        }
    }

    // Called only with the unique applying token at the VM commit boundary.
    // No foreign code runs with this internal lock held.
    pub(in crate::interp) fn commit(mut self) {
        let attempt = self.attempt.take().expect("owned applying reservation");
        self.mailbox.lock().unwrap_or_else(|poison| poison.into_inner())
            .order.commit_applied(&attempt).expect("unique applying reservation");
    }
}

impl Drop for ApplyingOffer {
    fn drop(&mut self) {
        if let Some(attempt) = self.attempt.take() {
            let _ = self.mailbox.lock().unwrap_or_else(|poison| poison.into_inner())
                .order.abort(&attempt);
        }
    }
}

/// The only mutation entry while this protected VM is live. No unsigned
/// candidate API, raw reload slot, path, or file watcher is exposed.
#[derive(Clone)]
pub struct ProtectedArchiveOffers<'a> {
    protection: Arc<Protection<'a>>,
    slot: Weak<Mutex<Option<PendingReload>>>,
    ordered: Option<Weak<Mutex<OrderedMailbox>>>,
}

impl ProtectedArchiveOffers<'_> {
    /// Verify, recheck, then offer. The first queued checked candidate wins;
    /// even another authentic image cannot replace it before consumption.
    /// Queued is not installed: the VM still controls safe-point admission,
    /// narrowing, initializer commit/rollback and worker retirement.
    /// Only owners explicitly opened in ordered mode compare release
    /// sequences. Enqueuing a release never advances the committed sequence.
    pub fn offer(&self, snapshot: &[u8]) -> Result<ProtectedOffer, ProtectedArchiveError> {
        use ProtectedArchiveError::*;
        self.protection.with_checked(snapshot, |checked, verified| {
            let slot = self.slot.upgrade().ok_or(OwnerGone)?;
            let mut pending = slot.lock().map_err(|_| MailboxUnavailable)?;
            if let Some(order) = &self.ordered {
                let order = order.upgrade().ok_or(OwnerGone)?;
                let mut order = order.lock().map_err(|_| MailboxUnavailable)?;
                let attempt = match order.order.reserve(verified) {
                    Ok(attempt) => attempt,
                    Err(OrderError::Busy) => return Ok(ProtectedOffer::PendingOccupied),
                    Err(other) => return Err(ReleaseOrder(other)),
                };
                if pending.is_some() || order.queued.is_some() {
                    let _ = order.order.abort(&attempt);
                    return Err(MailboxUnavailable);
                }
                order.queued = Some((checked.image, attempt));
            } else if pending.is_some() {
                return Ok(ProtectedOffer::PendingOccupied);
            }
            *pending = Some(PendingReload {
                program: checked.program,
                policy: ReloadPolicy::Archive(Some(checked.ceiling)),
                commit_notice: None,
                archive_image: Some(checked.image),
            });
            Ok(ProtectedOffer::Queued { release_sequence: checked.release_sequence })
        })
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
        Self::open_with_transport(host, SnapshotTransport::Signed(publisher), host_capabilities, snapshot, false)
    }

    /// Verify strictly increasing releases for this live signed App owner.
    /// This does not retain a rollback floor after the owner is recreated.
    /// Initializers, capabilities, and host effects retain the existing VM
    /// rules; this mode adds release ordering, not an external transaction.
    pub fn open_ordered(
        host: H,
        publisher: PublisherPolicy<'a>,
        host_capabilities: BTreeSet<String>,
        snapshot: &[u8],
    ) -> Result<Self, ProtectedArchiveError> {
        Self::open_with_transport(host, SnapshotTransport::Signed(publisher), host_capabilities, snapshot, true)
    }

    /// Open only an encrypted, publisher-authenticated App snapshot. The
    /// caller provisions the recipient policy once; all later offers inherit
    /// this exact mode and policy. Bare, signed-only, and invalid ciphertext
    /// are errors, never alternate admission routes.
    pub fn open_encrypted(
        host: H,
        policy: EncryptedPublisherPolicy<'a>,
        host_capabilities: BTreeSet<String>,
        snapshot: &[u8],
    ) -> Result<Self, ProtectedArchiveError> {
        Self::open_with_transport(host, SnapshotTransport::Encrypted(policy), host_capabilities, snapshot, false)
    }

    /// Encrypted-only equivalent of the session-ordered signed owner.
    pub fn open_encrypted_ordered(
        host: H,
        policy: EncryptedPublisherPolicy<'a>,
        host_capabilities: BTreeSet<String>,
        snapshot: &[u8],
    ) -> Result<Self, ProtectedArchiveError> {
        Self::open_with_transport(host, SnapshotTransport::Encrypted(policy), host_capabilities, snapshot, true)
    }

    fn open_with_transport(
        host: H,
        transport: SnapshotTransport<'a>,
        host_capabilities: BTreeSet<String>,
        snapshot: &[u8],
        ordered: bool,
    ) -> Result<Self, ProtectedArchiveError> {
        let protection = Arc::new(Protection { transport, host_capabilities });
        let vm = protection.with_checked(snapshot, |checked, verified| {
            let mut vm = Vm::new(host);
            if ordered {
                Vm::<H>::run_entry(&checked.program).map_err(ProtectedArchiveError::InvalidOrderedEntry)?;
            }
            vm.load_for_owned_archive_with_image(
                checked.program, ReloadPolicy::Archive(Some(checked.ceiling)), Some(checked.image),
            ).map_err(ProtectedArchiveError::Initialization)?;
            if ordered {
                vm.protected_release_order = Some(Arc::new(Mutex::new(OrderedMailbox {
                    order: ReleaseOrder::after_install(verified),
                    queued: None,
                })));
            }
            Ok(vm)
        })?;
        Ok(Self { vm, protection })
    }

    pub fn offers(&self) -> ProtectedArchiveOffers<'a> {
        ProtectedArchiveOffers {
            protection: Arc::clone(&self.protection),
            slot: Arc::downgrade(&self.vm.reload_slot),
            ordered: self.vm.protected_release_order.as_ref().map(Arc::downgrade),
        }
    }

    /// The in-session committed sequence/image, if this owner is ordered.
    pub fn committed_release(&self) -> Option<ReleaseStamp> {
        let mailbox = self.vm.protected_release_order.as_ref()?;
        Some(mailbox.lock().ok()?.order.committed())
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
    fn ordered_protected_app_advances_only_at_the_vm_commit_boundary() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[73; 32]).unwrap();
        let public = key.public_key().as_ref().try_into().unwrap();
        let publisher = PublisherPolicy::new(public, "game-client", "stable", ArchiveTarget::App).unwrap();
        let a = archive("hot var visits: int = 10; fn main() { visits += 1; Io.Println(visits); }", ArchiveTarget::App);
        let b = archive("hot var visits: int = 99; fn main() { visits += 10; Io.Println(visits); }", ArchiveTarget::App);
        let invalid = archive(r#"hot var visits: int = 99;
            fn stage(n: int) -> int { Io.Println("discard me"); return 1 / n; }
            let failure: int = stage(0);
            fn main() {}"#, ArchiveTarget::App);
        let signed = |seq, payload: &[u8]| {
            let wire = authored(&key, "stable", seq, payload);
            assert!(wire.len() <= 1024);
            wire
        };
        let mut owner = ProtectedOwnedArchive::open_ordered(
            BufferHost::new(), publisher, BTreeSet::from(["Io".into()]), &signed(8, &a),
        ).unwrap();
        let offers = owner.offers();
        let seq = |owner: &ProtectedOwnedArchive<'_, BufferHost>| owner.committed_release().unwrap().sequence().get();
        assert_eq!(owner.run().unwrap(), 0);
        assert_eq!(owner.vm.host().take_out(), "11\n");
        let queued = |release_sequence| ProtectedOffer::Queued { release_sequence };
        assert_eq!(offers.offer(&signed(9, &b)).unwrap(), queued(9));
        assert!(matches!(offers.offer(&signed(7, &a)), Err(ProtectedArchiveError::ReleaseOrder(OrderError::Stale))));
        assert!(matches!(offers.offer(&signed(8, &a)), Err(ProtectedArchiveError::ReleaseOrder(OrderError::Replay))));
        assert!(matches!(offers.offer(&signed(8, &b)), Err(ProtectedArchiveError::ReleaseOrder(OrderError::SequenceConflict))));
        assert!(matches!(offers.offer(&authored(&key, "beta", 12, &a)), Err(ProtectedArchiveError::Publisher(PublisherError::WrongAudience))));
        assert_eq!(offers.offer(&signed(10, &a)).unwrap(), ProtectedOffer::PendingOccupied);
        assert_eq!(seq(&owner), 8);
        assert_eq!(owner.run().unwrap(), 0);
        assert_eq!(owner.vm.host().take_out(), "21\n");
        let b_stamp = owner.committed_release().unwrap();
        assert_eq!(b_stamp.sequence().get(), 9);
        assert_eq!(owner.vm.installed_archive_image, Some(b_stamp.image()));
        assert_eq!(offers.offer(&signed(10, &invalid)).unwrap(), queued(10));
        assert_eq!(owner.run().unwrap(), 0, "old root can finish after a failed candidate");
        assert_eq!(owner.vm.host().take_out(), "31\n");
        assert!(owner.vm.host().take_err().contains("failed to initialize global"));
        assert_eq!(owner.committed_release(), Some(b_stamp));
        assert_eq!(owner.vm.installed_archive_image, Some(b_stamp.image()));
        assert_eq!(offers.offer(&signed(10, &a)).unwrap(), queued(10));
        assert_eq!(owner.run().unwrap(), 0);
        assert_eq!(owner.vm.host().take_out(), "32\n");
        assert_eq!(offers.offer(&signed(11, &a)).unwrap(), queued(11));
        assert_eq!(owner.run().unwrap(), 0);
        assert_eq!(owner.vm.host().take_out(), "33\n");
        assert_eq!(seq(&owner), 11);
        assert_eq!(owner.vm.reload_count, 2, "same image only advances the stamp");
        assert!(owner.finish_owned_workers().is_some());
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

    #[test]
    fn protected_encrypted_app_reuses_checked_admission_and_never_switches_transport() {
        use crate::wanglib::publisher::encrypted::seal_publisher_snapshot;
        use EncryptedPublisherError::{Authentication, Framing, UnsupportedVersion, WrongRecipient};
        const KEY: [u8; 32] = [53; 32];
        const RECIPIENT: [u8; 16] = [61; 16];
        const EPOCH: u32 = 7;
        let key = Ed25519KeyPair::from_seed_unchecked(&[43; 32]).unwrap();
        let public: [u8; 32] = key.public_key().as_ref().try_into().unwrap();
        let stable = PublisherPolicy::new(public, "game-client", "stable", ArchiveTarget::App).unwrap();
        let beta = PublisherPolicy::new(public, "game-client", "beta", ArchiveTarget::App).unwrap();
        let trusted = || EncryptedPublisherPolicy::new(&stable, &KEY, RECIPIENT, EPOCH).unwrap();
        let allowed = BTreeSet::from(["Io".to_owned()]);
        let initial = archive(
            "hot var visits: int = 10; fn main() { visits += 1; Io.Println(visits); }",
            ArchiveTarget::App,
        );
        let first = authored(&key, "stable", 8, &initial);
        let wire = seal_publisher_snapshot(&first, &trusted()).unwrap();
        assert!(wire.len() <= 1024, "keep this witness small");
        assert!(matches!(ProtectedOwnedArchive::open_encrypted(
            BufferHost::new(), trusted(), allowed.clone(), &first,
        ), Err(ProtectedArchiveError::Encrypted(Framing))));
        assert!(matches!(ProtectedOwnedArchive::open(
            BufferHost::new(), public, "game-client", "stable", ArchiveTarget::App, allowed.clone(), &wire,
        ), Err(ProtectedArchiveError::Publisher(PublisherError::Framing))));
        let mut owner = ProtectedOwnedArchive::open_encrypted(
            BufferHost::new(), trusted(), allowed, &wire,
        ).unwrap();
        let offers = owner.offers();
        assert_eq!(owner.run().unwrap(), 0);
        assert_eq!(owner.vm.host().take_out(), "11\n");
        let installed = owner.vm.installed_archive_image;

        let next = archive(
            "hot var visits: int = 99; fn main() { visits += 10; Io.Println(visits); }",
            ArchiveTarget::App,
        );
        let second = authored(&key, "stable", 4, &next);
        let valid = seal_publisher_snapshot(&second, &trusted()).unwrap();
        assert!(valid.len() <= 1024, "keep this witness small");
        assert_eq!(offers.offer(&valid).unwrap(), ProtectedOffer::Queued { release_sequence: 4 });
        let wrong_key = EncryptedPublisherPolicy::new(&stable, &[57; 32], RECIPIENT, EPOCH).unwrap();
        let wrong_recipient = EncryptedPublisherPolicy::new(&stable, &KEY, [69; 16], EPOCH).unwrap();
        let wrong_channel = EncryptedPublisherPolicy::new(&beta, &KEY, RECIPIENT, EPOCH).unwrap();
        let cross_target = archive("fn main() {}", ArchiveTarget::Server);
        let inner_server = seal_publisher_snapshot(&authored(&key, "stable", 4, &cross_target), &trusted()).unwrap();
        assert!(matches!(offers.offer(&inner_server),
            Err(ProtectedArchiveError::Archive(message)) if message.contains("E_ARCHIVE_TARGET")));
        let mut broken = valid.clone();
        *broken.last_mut().unwrap() ^= 1;
        let mut wrong_version = valid.clone();
        wrong_version[b"WANG.publisher.encrypted\0".len()] += 1;
        for (bad, expected) in [
            (second, Framing),
            (next.clone(), Framing),
            (broken, Authentication),
            (wrong_version, UnsupportedVersion),
            (seal_publisher_snapshot(&first, &wrong_key).unwrap(), Authentication),
            (seal_publisher_snapshot(&first, &wrong_recipient).unwrap(), WrongRecipient),
            (seal_publisher_snapshot(&authored(&key, "beta", 8, &initial), &wrong_channel).unwrap(), Authentication),
        ] {
            assert!(matches!(offers.offer(&bad), Err(ProtectedArchiveError::Encrypted(actual)) if actual == expected));
        }
        let next_stamp: [u8; 32] = Sha256::digest(&next).into();
        assert_eq!(owner.vm.installed_archive_image, installed);
        assert_eq!(owner.vm.reload_slot.lock().unwrap().as_ref().unwrap().archive_image, Some(next_stamp));
        assert_eq!(owner.vm.reload_count, 0);
        assert_eq!(owner.vm.host().take_out(), "");
        assert_eq!(owner.vm.host().take_err(), "");
        assert_eq!(owner.run().unwrap(), 0);
        assert_eq!(owner.vm.host().take_out(), "21\n");
        assert_eq!(owner.vm.host().take_err(), "");
        assert_eq!(owner.vm.installed_archive_image, Some(next_stamp));
        assert_eq!(owner.vm.reload_count, 1);
        assert!(owner.finish_owned_workers().is_some());
    }
}
