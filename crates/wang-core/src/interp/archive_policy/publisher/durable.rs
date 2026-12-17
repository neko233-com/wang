//! Private strict cold/reopen and idle assembly. No stock app/CLI or file
//! path can construct its provider or trusted sole-owner custody.
#![allow(dead_code)]

use super::*;
use crate::interp::protected_activation::{Applied, Outcome as VmOutcome, Release};

pub mod api;
#[cfg(test)]
mod encrypted_process;
mod prototype;
mod finite;
use crate::wanglib::publisher::activation_record::{
    store::{self, Binding, Lease, Outcome, PrepareError, Unavailable},
    Authority, Refusal,
};

/// Independently authorized sole running-owner fence for this exact
/// deployment, not just the shorter transaction lease. A real provider must
/// already have authenticated its principal and pinned its store/config.
/// This trait does not turn an ordinary directory into trusted authority.
trait OwnerFence {
    type Transaction<'t>: Lease where Self: 't;
    fn begin(&mut self) -> Result<Self::Transaction<'_>, Unavailable>;
}

impl Protection<'_> {
    fn activation_authority(&self) -> Authority<'_> {
        match &self.transport {
            SnapshotTransport::Signed(policy) => Authority::Signed(policy),
            SnapshotTransport::Encrypted(policy) => Authority::Encrypted(policy),
        }
    }
}

#[derive(Debug)]
enum Failure {
    Offer(ProtectedArchiveError),
    Order,
    Unavailable,
    Identity,
    Vm(LoadFailure),
}

/// Created only by strict first install or explicit enrolled reopen, with
/// VM, binding and policy from the same exact admitted wire.
struct DurableIdle<'a, H: Host, F: OwnerFence> {
    vm: Vm<H>,
    protection: Protection<'a>,
    active: Binding,
    fence: F,
}

fn release(binding: &Binding) -> Release {
    Release { image: binding.inner(), sequence: binding.sequence() }
}

fn exact_checked(candidate: &CheckedApp, binding: &Binding) -> bool {
    candidate.image == binding.inner() && candidate.release_sequence == binding.sequence().get()
}

/// Only the provisioned host may select this mode or issue either pin.
/// A bootstrap pin must bind the exact wire offered at this explicit first
/// install. Reopen names no external wire and never falls back to Fresh.
enum TrustedStart<'wire> {
    Fresh { wire: &'wire [u8], expected_wire_sha256: [u8; 32] },
    Enrolled { expected_record_sha256: [u8; 32] },
}

impl<'a, H: Host, F: OwnerFence> DurableIdle<'a, H, F> {
    #[cfg(test)]
    fn start(host: H, protection: Protection<'a>, mut fence: F, trusted: TrustedStart<'_>)
        -> Result<Self, Failure>
    {
        let mut transaction = fence.begin().map_err(|_| Failure::Unavailable)?;
        let (vm, active) = Self::start_under(host, &protection, &mut transaction, trusted)?;
        drop(transaction);
        Ok(Self { vm, protection, active, fence })
    }

    fn start_under(
        host: H,
        protection: &Protection<'a>,
        transaction: &mut impl Lease,
        trusted: TrustedStart<'_>,
    ) -> Result<(Vm<H>, Binding), Failure> {
        Self::start_proved_under(host, protection, transaction, trusted, |_| Ok(()))
            .map(|(vm, active, ())| (vm, active))
    }

    // The checked App is authenticated before validation, and the exact Arc
    // consumed here is the one later installed. Ordinary SDK supplies no
    // extra restriction; the private finite witness requires an exact proof.
    fn start_proved_under<P>(
        host: H,
        protection: &Protection<'a>,
        transaction: &mut impl Lease,
        trusted: TrustedStart<'_>,
        proof: impl FnOnce(&CheckedApp) -> Result<P, Failure>,
    ) -> Result<(Vm<H>, Binding, P), Failure> {
        let mut vm = Vm::new(host);
        let authority = protection.activation_authority();
        let (active, proved) = match trusted {
            TrustedStart::Fresh { wire, expected_wire_sha256 } => {
                // Authenticate and bound the wire before hashing; offline
                // startup names must not select the publisher or audience.
                let checked = protection.with_checked(wire, |checked, _| Ok(checked)).map_err(Failure::Offer)?;
                let actual: [u8; 32] = Sha256::digest(wire).into();
                if actual != expected_wire_sha256 { return Err(Failure::Identity); }
                let proved = proof(&checked)?;
                let proposed = store::prepare(transaction, authority, &store::Slot::Fresh, wire)
                    .map_err(|_| Failure::Unavailable)?;
                let binding = proposed.candidate_binding();
                if proposed.prior_binding().is_some() || !exact_checked(&checked, &binding) {
                    return Err(Failure::Identity);
                }
                vm.activate_checked_cold(release(&binding), checked.program, checked.ceiling, || {
                    match proposed.commit() {
                        Outcome::Committed => VmOutcome::Committed,
                        Outcome::NotCommitted => VmOutcome::NotCommitted,
                        Outcome::Indeterminate => VmOutcome::Indeterminate,
                    }
                }).map_err(Failure::Vm)?;
                (binding, proved)
            }
            TrustedStart::Enrolled { expected_record_sha256 } => {
                let (binding, wire) = store::reopen(transaction, authority, expected_record_sha256)
                    .map_err(|_| Failure::Unavailable)?;
                let checked = protection.with_checked(&wire, |checked, _| Ok(checked)).map_err(Failure::Offer)?;
                if !exact_checked(&checked, &binding) { return Err(Failure::Identity); }
                let proved = proof(&checked)?;
                // Sole owner plus this SAME held transaction keep the
                // authenticated record stable through strict initialization.
                // Reopen observes prior authority; it never stages or writes.
                vm.activate_checked_cold(release(&binding), checked.program, checked.ceiling,
                    || VmOutcome::Committed).map_err(Failure::Vm)?;
                (binding, proved)
            }
        };
        Ok((vm, active, proved))
    }
}

impl<H: Host, F: OwnerFence> DurableIdle<'_, H, F> {
    fn activate(&mut self, wire: &[u8]) -> Result<Applied, Failure> {
        self.activate_proved(wire, |_| Ok(())).map(|(applied, ())| applied)
    }

    // Certify an optional private consumer against the same checked App
    // and proposed release the existing transaction would install.
    fn activate_proved<P>(
        &mut self, wire: &[u8], proof: impl FnOnce(&CheckedApp) -> Result<P, Failure>,
    ) -> Result<(Applied, P), Failure> {
        if self.vm.activation_quarantined() { return Err(Failure::Unavailable); }
        // App/ABI/ceiling admission authenticates this exact immutable slice;
        // the store cannot substitute another wire or reconstruct the offer.
        let checked = self.protection.with_checked(wire, |checked, _| Ok(checked)).map_err(Failure::Offer)?;
        let authority = self.protection.activation_authority();
        let mut transaction = self.fence.begin().map_err(|_| {
            self.vm.quarantine_activation();
            Failure::Unavailable
        })?;
        let expected = self.active.slot();
        let proposal = store::prepare(&mut transaction, authority, &expected, wire).map_err(|err| {
            if err == PrepareError::Refused(Refusal::NotNewer) { Failure::Order }
            else {
                self.vm.quarantine_activation();
                Failure::Unavailable
            }
        })?;
        let next = proposal.candidate_binding();
        if proposal.prior_binding() != Some(&self.active) || !exact_checked(&checked, &next) {
            self.vm.quarantine_activation();
            return Err(Failure::Identity);
        }
        let proved = proof(&checked)?;
        // Prepare is read-only. Acquire no new lock: hold the same transaction
        // across VM staging, then rebuild its borrowed token against the
        // exact two authenticated bindings so the closure can OWN the lease.
        // This lets it drop that lease before any post-commit host dispatch.
        drop(proposal);
        let installed = release(&self.active);
        let candidate = release(&next);
        let active = &mut self.active;
        let commit = move || {
            let observed = match store::prepare(&mut transaction, authority, &expected, wire) {
                Ok(proposal) if proposal.prior_binding() == Some(&*active)
                    && proposal.candidate_binding() == next => proposal.commit(),
                _ => Outcome::Indeterminate,
            };
            drop(transaction);
            match observed {
                Outcome::Committed => {
                    // No effect or fallible operation between the two in-memory
                    // publications. W171 updates its VM before host dispatch.
                    *active = next;
                    VmOutcome::Committed
                }
                Outcome::NotCommitted => VmOutcome::NotCommitted,
                Outcome::Indeterminate => VmOutcome::Indeterminate,
            }
        };
        self.vm.activate_checked_hot(installed, candidate, checked.program, checked.ceiling, commit)
            .map(|applied| (applied, proved))
            .map_err(Failure::Vm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use store::Slot;
    use crate::{driver::{build_sources, Build}, wanglib::{encode_for, publisher::activation_record::RECORD_BYTES}};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::{cell::RefCell, collections::BTreeMap, panic::{catch_unwind, AssertUnwindSafe}, rc::Rc};

    struct State {
        slot: Slot,
        wires: BTreeMap<[u8; 32], Vec<u8>>,
        leased: bool,
        writes: usize,
        change: Change,
        unreadable: bool,
    }

    #[derive(Clone, Copy)]
    enum Change { Reject, CommitLostAck, CommitButUnreadable }

    struct TestFence(Rc<RefCell<State>>);
    struct TestTransaction(Rc<RefCell<State>>);
    impl Drop for TestTransaction {
        fn drop(&mut self) { self.0.borrow_mut().leased = false; }
    }
    impl OwnerFence for TestFence {
        type Transaction<'t> = TestTransaction where Self: 't;
        fn begin(&mut self) -> Result<TestTransaction, Unavailable> {
            let mut state = self.0.borrow_mut();
            if state.leased { return Err(Unavailable); }
            state.leased = true;
            Ok(TestTransaction(Rc::clone(&self.0)))
        }
    }
    impl Lease for TestTransaction {
        fn slot(&mut self) -> Result<Slot, Unavailable> {
            let state = self.0.borrow();
            if state.unreadable { Err(Unavailable) } else { Ok(state.slot.clone()) }
        }
        fn wire(&mut self, digest: &[u8; 32], max: usize) -> Result<Vec<u8>, Unavailable> {
            self.0.borrow().wires.get(digest).filter(|wire| wire.len() <= max).cloned().ok_or(Unavailable)
        }
        fn stage(&mut self, digest: &[u8; 32], exact_wire: &[u8]) -> Result<(), Unavailable> {
            let mut state = self.0.borrow_mut();
            let stored = state.wires.entry(*digest).or_insert_with(|| exact_wire.to_vec());
            if stored.as_slice() == exact_wire { Ok(()) } else { Err(Unavailable) }
        }
        fn replace(&mut self, expected: &Slot, next: &Slot) -> Result<(), Unavailable> {
            let mut state = self.0.borrow_mut();
            if &state.slot != expected { return Err(Unavailable); }
            state.writes += 1;
            match state.change {
                Change::Reject => {},
                Change::CommitLostAck | Change::CommitButUnreadable => state.slot = next.clone(),
            }
            if matches!(state.change, Change::CommitButUnreadable) { state.unreadable = true; }
            Err(Unavailable)
        }
    }

    struct HostWitness(Rc<RefCell<State>>);
    impl Host for HostWitness {
        fn print(&mut self, text: &str) {
            assert_eq!(text, "published\n");
            assert!(!self.0.borrow().leased, "host dispatch under transaction lock");
            panic!("fixture: host interrupted after publication");
        }
        fn eprint(&mut self, _: &str) { panic!("unexpected stderr"); }
        fn now_ms(&mut self) -> i64 { 0 }
    }

    pub(super) fn package(text: &str) -> Vec<u8> {
        let program = build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap();
        let mut build = Build::from_checked(program, ".".into(), "game", "1");
        build.allowed_modules = Some(BTreeSet::from(["Io".to_owned()]));
        encode_for(&build, "app").unwrap()
    }

    pub(super) fn signed(key: &Ed25519KeyPair, seq: u64, payload: &[u8]) -> Vec<u8> {
        let mut wire = b"WANG.publisher.snapshot\0".to_vec();
        wire.extend_from_slice(&[1, 4, 6, 3]);
        wire.extend_from_slice(&seq.to_le_bytes());
        wire.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        wire.extend_from_slice(b"gamestableapp");
        wire.extend_from_slice(payload);
        let signature = key.sign(&wire);
        wire.extend_from_slice(signature.as_ref());
        wire
    }

    #[test]
    fn exact_checked_idle_apply_keeps_pin_on_lost_ack_and_host_unwind() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[57; 32]).unwrap();
        let public = key.public_key().as_ref().try_into().unwrap();
        let protection = Protection {
            transport: SnapshotTransport::Signed(
                PublisherPolicy::new(public, "game", "stable", ArchiveTarget::App).unwrap(),
            ),
            host_capabilities: BTreeSet::from(["Io".to_owned()]),
        };
        let a = package("hot var visits: int = 7; fn main() {}");
        let b = package(r#"hot var visits: int = 9;
            fn init() -> int { Io.Println("published"); return 4; }
            let staged: int = init(); fn main() {}"#);
        let state = Rc::new(RefCell::new(State {
            slot: Slot::Fresh, wires: BTreeMap::new(), leased: false, writes: 0,
            change: Change::CommitLostAck, unreadable: false,
        }));
        let mut fence = TestFence(Rc::clone(&state));
        // Quiet, in-memory seeded incumbent only. Not a durable cold path.
        let a_wire = signed(&key, 41, &a);
        let binding = {
            let mut lease = fence.begin().ok().unwrap();
            let p = store::prepare(&mut lease, protection.activation_authority(), &Slot::Fresh, &a_wire).unwrap();
            let binding = p.candidate_binding();
            assert_eq!(p.commit(), Outcome::Committed);
            binding
        };
        let mut vm = Vm::new(HostWitness(Rc::clone(&state)));
        let checked = protection.with_checked(&a_wire, |checked, _| Ok(checked)).unwrap();
        vm.load_for_owned_archive_with_image(checked.program, ReloadPolicy::Archive(Some(checked.ceiling)),
            Some(checked.image)).unwrap();
        let mut owner = DurableIdle { vm, protection, active: binding, fence };

        let mut invalid = signed(&key, 42, &b);
        *invalid.last_mut().unwrap() ^= 1;
        assert!(matches!(owner.activate(&invalid), Err(Failure::Offer(_))));
        assert_eq!(state.borrow().writes, 1);

        state.borrow_mut().change = Change::Reject;
        let b_wire = signed(&key, 42, &b);
        assert!(matches!(owner.activate(&b_wire), Err(Failure::Vm(_))));
        assert_eq!(owner.active.sequence().get(), 41);
        assert_eq!(owner.vm.installed_archive_image, Some(owner.active.inner()));

        state.borrow_mut().change = Change::CommitLostAck;
        // Reject assertion panics from wrong output or a still-held lease.
        // This is an unwind-only test, not a process-abort claim.
        let payload = catch_unwind(AssertUnwindSafe(|| owner.activate(&b_wire)))
            .expect_err("the designated post-publication host panic must unwind");
        assert_eq!(payload.downcast_ref::<&'static str>().copied(),
            Some("fixture: host interrupted after publication"));
        assert_eq!(owner.active.sequence().get(), 42);
        assert_eq!(owner.vm.protected_sequence, Some(owner.active.sequence()));
        assert_eq!(owner.vm.installed_archive_image, Some(owner.active.inner()));
        assert!(owner.active.slot() == state.borrow().slot);
        let Slot::Enrolled(record) = owner.active.slot() else { panic!("not enrolled") };
        assert_eq!(record.len(), RECORD_BYTES);
        assert_eq!(state.borrow().writes, 3);
        assert!(!state.borrow().leased);

        let b_reissued = signed(&key, 43, &b);
        assert_eq!(owner.activate(&b_reissued).unwrap(), Applied::MetadataOnly);
        assert_eq!(owner.active.sequence().get(), 43);
        assert!(owner.active.slot() == state.borrow().slot);
        assert_eq!(state.borrow().writes, 4);
    }

    #[test]
    fn strict_fresh_and_exact_enrolled_start_never_fallback_or_publish_early() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[58; 32]).unwrap();
        let public: [u8; 32] = key.public_key().as_ref().try_into().unwrap();
        let protection = || Protection {
            transport: SnapshotTransport::Signed(
                PublisherPolicy::new(public, "game", "stable", ArchiveTarget::App).unwrap(),
            ),
            host_capabilities: BTreeSet::from(["Io".to_owned()]),
        };
        let state = Rc::new(RefCell::new(State {
            slot: Slot::Fresh, wires: BTreeMap::new(), leased: false, writes: 0,
            change: Change::CommitLostAck, unreadable: false,
        }));
        let allowed = signed(&key, 41, &package("hot var visits: int = 7; fn main() {}"));
        let withheld = signed(&key, 41, &package(r#"
            fn init() -> int { Io.Println("must not escape cold initialization"); return 1; }
            let side_effect: int = init(); fn main() {}"#));
        let open = |wire: &[u8], pin| DurableIdle::start(
            HostWitness(Rc::clone(&state)), protection(), TestFence(Rc::clone(&state)),
            TrustedStart::Fresh { wire, expected_wire_sha256: pin },
        );
        let zero = [0; 32];
        assert!(matches!(open(&allowed, zero), Err(Failure::Identity)));
        let Err(Failure::Vm(LoadFailure::Initialization(diags))) =
            open(&withheld, Sha256::digest(&withheld).into())
            else { panic!("cold console must fail in the protected initializer") };
        assert_eq!(diags[0].code.as_deref(), Some("E_PROTECTED_ACTIVATION_EFFECT"));
        assert!(state.borrow().slot == Slot::Fresh);
        assert!(state.borrow().wires.is_empty());
        assert_eq!(state.borrow().writes, 0);

        state.borrow_mut().change = Change::Reject;
        let allowed_pin = Sha256::digest(&allowed).into();
        assert!(matches!(open(&allowed, allowed_pin), Err(Failure::Vm(_))));
        assert!(state.borrow().slot == Slot::Fresh);
        assert_eq!(state.borrow().writes, 1);

        state.borrow_mut().change = Change::CommitLostAck;
        let owner = open(&allowed, allowed_pin).unwrap();
        assert_eq!(owner.vm.protected_sequence, Some(owner.active.sequence()));
        assert_eq!(owner.vm.installed_archive_image, Some(owner.active.inner()));
        assert_eq!(owner.active.sequence().get(), 41);
        let Slot::Enrolled(record) = owner.active.slot() else { panic!("not enrolled") };
        let record_pin = Sha256::digest(record).into();
        drop(owner);

        let reopen = |pin| DurableIdle::start(
            HostWitness(Rc::clone(&state)), protection(), TestFence(Rc::clone(&state)),
            TrustedStart::Enrolled { expected_record_sha256: pin },
        );
        assert!(matches!(reopen(zero), Err(Failure::Unavailable)));
        let stable = reopen(record_pin).unwrap();
        assert_eq!(stable.active.sequence().get(), 41);
        assert_eq!(stable.vm.protected_sequence, Some(stable.active.sequence()));
        assert!(stable.active.slot() == state.borrow().slot);
        drop(stable);
        assert!(matches!(open(&allowed, allowed_pin), Err(Failure::Unavailable)));
        assert_eq!(state.borrow().writes, 2);

        let stored_wire: [u8; 32] = Sha256::digest(&allowed).into();
        state.borrow_mut().wires.get_mut(&stored_wire).unwrap()[0] ^= 1;
        assert!(matches!(reopen(record_pin), Err(Failure::Unavailable)));
        assert_eq!(state.borrow().writes, 2);
        assert!(state.borrow().slot == Slot::Enrolled(record));

        let uncertain = Rc::new(RefCell::new(State {
            slot: Slot::Fresh, wires: BTreeMap::new(), leased: false, writes: 0,
            change: Change::CommitButUnreadable, unreadable: false,
        }));
        let boot_uncertain = || DurableIdle::start(
            HostWitness(Rc::clone(&uncertain)), protection(), TestFence(Rc::clone(&uncertain)),
            TrustedStart::Fresh { wire: &allowed, expected_wire_sha256: allowed_pin },
        );
        let Err(Failure::Vm(LoadFailure::Initialization(diags))) = boot_uncertain()
            else { panic!("ambiguous first CAS must return no owner") };
        assert_eq!(diags[0].code.as_deref(), Some("E_PROTECTED_ACTIVATION_UNKNOWN"));
        assert!(!uncertain.borrow().leased);
        assert_eq!(uncertain.borrow().writes, 1);
        assert!(matches!(boot_uncertain(), Err(Failure::Unavailable)));
        assert_eq!(uncertain.borrow().writes, 1);
    }


    #[test]
    fn finite_int32_health_probe_preflights_before_first_commit_and_consumes_owner() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[61; 32]).unwrap();
        let public = key.public_key().as_ref().try_into().unwrap();
        let protection = || Protection {
            transport: SnapshotTransport::Signed(
                PublisherPolicy::new(public, "game", "stable", ArchiveTarget::App).unwrap(),
            ),
            host_capabilities: BTreeSet::from(["Io".to_owned()]),
        };
        let state = Rc::new(RefCell::new(State {
            slot: Slot::Fresh, wires: BTreeMap::new(), leased: false, writes: 0,
            change: Change::CommitLostAck, unreadable: false,
        }));
        let prepare = |wire: &[u8]| prototype::Prototype::prepare_fresh(
            protection(), TestFence(Rc::clone(&state)), wire, Sha256::digest(wire).into(),
        );
        for source in [
            "let hp: int32 = 99; fn main() -> int32 { return hp; }",
            "fn main() -> int32 { Io.Println(99); return 99; }",
            "fn main() -> int32 { while (true) {} return 99; }",
            "fn damage() -> int32 { return 35; } fn main() -> int32 { return damage(); }",
            "fn main() -> int32 { return 1 / 1; }",
        ] {
            let wire = signed(&key, 41, &package(source));
            let Err(Failure::Vm(LoadFailure::Preflight(diags))) = prepare(&wire) else {
                panic!("valid signed but unsupported prototype reached startup");
            };
            assert_eq!(diags[0].code.as_deref(), Some("E_PROTECTED_PROTOTYPE"));
            assert_eq!(state.borrow().writes, 0);
            assert!(state.borrow().wires.is_empty());
            assert!(!state.borrow().leased);
        }

        let healthy = signed(&key, 41, &package(
            "// health after a hit and recovery\nfn main() -> int32 { let health: int32 = 100; return health - (20 + 15) + 12; }",
        ));
        let mut corrupt = healthy.clone();
        *corrupt.last_mut().unwrap() ^= 1;
        assert!(matches!(prepare(&corrupt), Err(Failure::Offer(_))));
        assert!(state.borrow().slot == Slot::Fresh);
        assert_eq!(state.borrow().writes, 0);

        let prepared = prepare(&healthy).ok().expect("exact finite authored health probe");
        assert!(prepared.has_runtime_arithmetic(), "the positive fixture must exercise actual Int32 VM arithmetic");
        assert!(!state.borrow().leased);
        assert_eq!(state.borrow().writes, 1);
        let before = state.borrow().slot.clone();
        assert_eq!(prepared.run_once().unwrap(), 77);
        assert!(state.borrow().slot == before);
        assert!(!state.borrow().leased);
        assert_eq!(state.borrow().writes, 1);
    }

    #[test]
    fn encrypted_finite_first_package_runs_only_the_exact_pinned_wire_once() {
        use crate::wanglib::publisher::encrypted::{seal_publisher_snapshot, EncryptedPublisherError};

        const ROOT: [u8; 32] = [80; 32];
        const OTHER_ROOT: [u8; 32] = [81; 32];
        const RECIPIENT: [u8; 16] = [82; 16];
        const EPOCH: u32 = 6;
        let key = Ed25519KeyPair::from_seed_unchecked(&[79; 32]).unwrap();
        let publisher = PublisherPolicy::new(key.public_key().as_ref().try_into().unwrap(),
            "game", "stable", ArchiveTarget::App).unwrap();
        let encryption = || EncryptedPublisherPolicy::new(&publisher, &ROOT, RECIPIENT, EPOCH).unwrap();
        let protection = || Protection {
            transport: SnapshotTransport::Encrypted(encryption()),
            host_capabilities: BTreeSet::new(),
        };
        let image = package(r#"
            // Recovery after a hit; this is a finite health check, not gameplay.
            fn main() -> int32 { let health: int32 = 100; return health - (20 + 15) + 12; }
        "#);
        let plain = signed(&key, 41, &image);
        let wire = seal_publisher_snapshot(&plain, &encryption()).unwrap();
        let resealed = seal_publisher_snapshot(&plain, &encryption()).unwrap();
        let incorrect = EncryptedPublisherPolicy::new(&publisher, &OTHER_ROOT, RECIPIENT, EPOCH).unwrap();
        let wrong_key = seal_publisher_snapshot(&plain, &incorrect).unwrap();
        let mut tampered = wire.clone();
        *tampered.last_mut().unwrap() ^= 1;
        let pinned: [u8; 32] = Sha256::digest(&wire).into();
        let state = Rc::new(RefCell::new(State {
            slot: Slot::Fresh, wires: BTreeMap::new(), leased: false, writes: 0,
            change: Change::CommitLostAck, unreadable: false,
        }));
        let prepare = |bytes: &[u8]| prototype::Prototype::prepare_fresh(
            protection(), TestFence(Rc::clone(&state)), bytes, pinned,
        );
        for refused in [&tampered, &wrong_key] {
            assert!(matches!(prepare(refused), Err(Failure::Offer(ProtectedArchiveError::Encrypted(
                EncryptedPublisherError::Authentication)))));
        }
        assert_ne!(wire, resealed);
        assert!(matches!(prepare(&resealed), Err(Failure::Identity)));
        assert!(state.borrow().slot == Slot::Fresh);
        assert_eq!(state.borrow().writes, 0);
        assert!(state.borrow().wires.is_empty());

        let first = prepare(&wire).ok().expect("pinned authenticated finite App");
        assert!(first.has_runtime_arithmetic());
        assert!(!state.borrow().leased);
        assert_eq!(first.run_once().unwrap(), 77);
        let after = state.borrow();
        assert_eq!(after.writes, 1);
        assert_eq!(after.wires.len(), 1);
        assert_eq!(after.wires[&pinned], wire);
        let Slot::Enrolled(record) = &after.slot else { panic!("finite App not enrolled") };
        let inner: [u8; 32] = Sha256::digest(&image).into();
        assert_eq!(&record[48..80], &inner[..]);
        assert_eq!(&record[80..], &pinned[..]);
    }
}
