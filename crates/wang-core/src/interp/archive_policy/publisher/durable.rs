//! Private idle assembly, deliberately without first-install or cold-reopen.
//! No stock app/CLI or file path can construct its provider or warm custody.
#![allow(dead_code)]

use super::*;
use crate::interp::protected_activation::{Applied, Outcome as VmOutcome, Release};
use crate::wanglib::publisher::activation_record::{
    store::{self, Binding, Lease, Outcome, PrepareError, Unavailable},
    Authority, Refusal,
};

/// Independently authorized sole running-owner fence for this exact
/// deployment, not just the shorter transaction lease. A real provider must
/// already have authenticated its principal and pinned its store/config.
/// This trait does not turn an ordinary directory into trusted authority.
trait OwnerFence {
    type Transaction: Lease;
    fn begin(&mut self) -> Result<Self::Transaction, Unavailable>;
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

/// Only a future verified cold/reopen path may create the warm tuple. It
/// must derive live VM, binding and policy from the same admitted store wire
/// before making the owner available. Never wrap an ordinary or ordered VM.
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

impl<H: Host, F: OwnerFence> DurableIdle<'_, H, F> {
    fn activate(&mut self, wire: &[u8]) -> Result<Applied, Failure> {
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
    }

    #[derive(Clone, Copy)]
    enum Change { Reject, CommitLostAck }

    struct TestFence(Rc<RefCell<State>>);
    struct TestTransaction(Rc<RefCell<State>>);
    impl Drop for TestTransaction {
        fn drop(&mut self) { self.0.borrow_mut().leased = false; }
    }
    impl OwnerFence for TestFence {
        type Transaction = TestTransaction;
        fn begin(&mut self) -> Result<TestTransaction, Unavailable> {
            let mut state = self.0.borrow_mut();
            if state.leased { return Err(Unavailable); }
            state.leased = true;
            Ok(TestTransaction(Rc::clone(&self.0)))
        }
    }
    impl Lease for TestTransaction {
        fn slot(&mut self) -> Result<Slot, Unavailable> { Ok(self.0.borrow().slot.clone()) }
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
            if matches!(state.change, Change::CommitLostAck) { state.slot = next.clone(); }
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

    fn package(text: &str) -> Vec<u8> {
        let program = build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap();
        let mut build = Build::from_checked(program, ".".into(), "game", "1");
        build.allowed_modules = Some(BTreeSet::from(["Io".to_owned()]));
        encode_for(&build, "app").unwrap()
    }

    fn signed(key: &Ed25519KeyPair, seq: u64, payload: &[u8]) -> Vec<u8> {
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
            slot: Slot::Fresh, wires: BTreeMap::new(), leased: false, writes: 0, change: Change::CommitLostAck,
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
}
