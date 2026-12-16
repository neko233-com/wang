//! Private idle protected App publication gate. A caller must authenticate
//! exact installed and candidate identities, check the archive/ceiling, then
//! supply a conditionally committed host transaction for that exact offer.
//! This is not a store, enrollment API, worker cutoff, or mailbox integration.
#![allow(dead_code)] // The protected owner is not wired to a trusted store yet.

use super::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gate {
    Idle,
    Evaluating,
    Denied,
    Quarantined,
}

#[derive(Clone, Copy)]
pub(super) struct Release {
    pub(super) image: [u8; 32],
    pub(super) sequence: std::num::NonZeroU64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome { Committed, NotCommitted, Indeterminate }

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Applied { Reloaded, MetadataOnly }

// An unwinding panic is uncertain. Abort-configured builds terminate rather
// than returning to either generation; no rollback is claimed for that case.
fn certify<H: Host>(commit: impl FnOnce() -> Outcome) -> Result<(), (Diagnostic, bool)> {
    let outcome = catch_unwind(AssertUnwindSafe(commit)).unwrap_or(Outcome::Indeterminate);
    match outcome {
        Outcome::Committed => Ok(()),
        Outcome::NotCommitted => Err((Diagnostic::error_code(None, Span::default(),
            "E_PROTECTED_ACTIVATION_REJECTED", "independent host did not commit the candidate"), false)),
        Outcome::Indeterminate => Err((Vm::<H>::activation_unknown(), true)),
    }
}

impl<H: Host> Vm<H> {
    /// Start a completely fresh checked App and publish its authenticated
    /// identity only after strict (no console, builtin or host effect) global
    /// initialization and either confirmed first commit or authenticated reopen.
    pub(super) fn activate_checked_cold(
        &mut self,
        candidate: Release,
        project: Arc<CheckedProject>,
        ceiling: BTreeSet<String>,
        certify_start: impl FnOnce() -> Outcome,
    ) -> Result<(), LoadFailure> {
        if self.activation_gate.get() != Gate::Idle || self.project.is_some()
            || self.installed_archive_image.is_some() || self.protected_sequence.is_some()
            || self.publication_phase != PublicationPhase::Idle || self.call_depth != 0
            || self.scheduler.is_some() || self.in_worker || self.owned_archive_stop.is_some()
            || self.analysis.is_some() || self.profiler.is_some() || !self.mocks.is_empty()
            || self.current_task.is_some() || self.fallible_task || self.cancel_flag.is_some()
            || self.protected_release_order.is_some()
            || Arc::strong_count(&self.reload_slot) != 1 || Arc::weak_count(&self.reload_slot) != 0
            || !self.reload_slot.try_lock().is_ok_and(|pending| pending.is_none())
        {
            return Err(LoadFailure::Preflight(vec![Diagnostic::error_code(None, Span::default(),
                "E_PROTECTED_ACTIVATION_OWNER", "protected startup requires a fresh exclusive idle owner")]));
        }
        Self::run_entry(&project).map_err(|diag| LoadFailure::Preflight(vec![diag]))?;
        self.activation_gate.set(Gate::Evaluating);
        let result = self.load_staged_before_publish(
            project, false, ReloadPolicy::Archive(Some(ceiling)),
            PublicationPhase::OwnedArchiveInitialization, Some(candidate.image),
            Some(candidate.sequence), || certify::<H>(certify_start), || {},
        );
        if !self.activation_quarantined() {
            self.activation_gate.set(Gate::Idle);
        }
        if result.is_ok() {
            self.owned_archive_cold_installed = true;
        }
        result
    }

    /// One exclusive, idle VM with no scheduler or callbacks in flight.
    /// The future protected owner must serialize this with checked offer,
    /// caller authority, and metadata. No source-watch/public load uses it.
    /// The store callback is non-reentrant and gets no VM/host handles.
    pub(super) fn activate_checked_hot(
        &mut self,
        installed: Release,
        candidate: Release,
        project: Arc<CheckedProject>,
        ceiling: BTreeSet<String>,
        commit: impl FnOnce() -> Outcome,
    ) -> Result<Applied, LoadFailure> {
        if self.activation_quarantined() {
            return Err(LoadFailure::Preflight(vec![Self::activation_unknown()]));
        }
        if self.activation_gate.get() != Gate::Idle || self.project.is_none()
            || self.publication_phase != PublicationPhase::Idle || self.call_depth != 0
            || self.scheduler.is_some() || self.in_worker || self.owned_archive_stop.is_some()
            || self.analysis.is_some() || self.profiler.is_some() || !self.mocks.is_empty()
            || self.current_task.is_some() || self.fallible_task || self.cancel_flag.is_some()
            || self.protected_release_order.is_some()
            || Arc::strong_count(&self.reload_slot) != 1 || Arc::weak_count(&self.reload_slot) != 0
            || !self.reload_slot.try_lock().is_ok_and(|pending| pending.is_none())
            || !self.allowed_modules.as_ref().is_some_and(|allowed| ceiling.is_subset(allowed))
            || (candidate.image == installed.image && self.allowed_modules.as_ref() != Some(&ceiling))
            || self.installed_archive_image != Some(installed.image)
            || self.protected_sequence.is_some_and(|sequence| sequence != installed.sequence)
            || candidate.sequence <= installed.sequence
            || (candidate.image != installed.image && self.reload_count == u64::MAX)
        {
            return Err(LoadFailure::Preflight(vec![Diagnostic::error_code(None, Span::default(),
                "E_PROTECTED_ACTIVATION_OWNER", "protected update needs an idle exact owner and a higher release")]));
        }
        Self::run_entry(&project).map_err(|diag| LoadFailure::Preflight(vec![diag]))?;
        if candidate.image == installed.image {
            // A distinct higher release of the exact active image must still
            // commit its record. No initializer rerun, new policy, or counter.
            return match certify::<H>(commit) {
                Ok(()) => { self.protected_sequence = Some(candidate.sequence); Ok(Applied::MetadataOnly) }
                Err((diag, unknown)) => {
                    if unknown { self.quarantine_activation(); }
                    Err(LoadFailure::Initialization(vec![diag]))
                }
            };
        }
        self.activation_gate.set(Gate::Evaluating);
        let installed = self.load_staged_before_publish(
            project, true, ReloadPolicy::Archive(Some(ceiling)),
            PublicationPhase::ColdInitialization, Some(candidate.image),
            Some(candidate.sequence), || certify::<H>(commit), || {},
        );
        if !self.activation_quarantined() {
            self.activation_gate.set(Gate::Idle);
        }
        installed.map(|()| Applied::Reloaded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{driver::build_sources, host::BufferHost};
    use std::{cell::Cell, num::NonZeroU64};

    fn project(source: &str) -> Arc<CheckedProject> {
        build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap()
    }

    fn release(byte: u8, sequence: u64) -> Release {
        Release { image: [byte; 32], sequence: NonZeroU64::new(sequence).unwrap() }
    }

    fn io() -> BTreeSet<String> { BTreeSet::from(["Io".into()]) }

    fn owner() -> (Vm<BufferHost>, Arc<CheckedProject>, Release) {
        let mut vm = Vm::new(BufferHost::new());
        let old = project("hot var visits: int = 7; fn main() {}");
        let id = release(1, 41);
        vm.load_for_owned_archive_with_image(
            old.clone(), ReloadPolicy::Archive(Some(io())), Some(id.image),
        ).unwrap();
        (vm, old, id)
    }

    #[test]
    fn definite_rejection_rolls_back_and_committed_candidate_publishes_buffer() {
        let (mut vm, old, a) = owner();
        let b = release(2, 42);
        let new = project(r#"hot var visits: int = 99;
            fn init() -> int { Io.Println("candidate"); return 14; }
            let staged: int = init(); fn main() {}"#);
        let proposed = Cell::new(0);
        let reject = vm.activate_checked_hot(a, b, new.clone(), io(), || {
            proposed.set(proposed.get() + 1);
            Outcome::NotCommitted
        });
        assert!(reject.is_err());
        assert_eq!(proposed.get(), 1);
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
        assert_eq!(vm.installed_archive_image, Some(a.image));
        assert_eq!(vm.reload_count, 0);
        assert!(vm.host().out.is_empty());
        assert_eq!(vm.activate_checked_hot(a, b, new.clone(), io(), || Outcome::Committed).unwrap(),
            Applied::Reloaded);
        assert!(Arc::ptr_eq(vm.project().unwrap(), &new));
        assert_eq!(vm.installed_archive_image, Some(b.image));
        assert_eq!(vm.reload_count, 1);
        assert_eq!(vm.host().out, "candidate\n");
    }

    #[test]
    fn blocked_builtin_and_panicking_host_commit_cannot_publish_or_retry() {
        let (mut vm, old, a) = owner();
        let b = release(2, 42);
        let denied = project("let staged: string = Io.ReadLine(); fn main() {}");
        let proposed = Cell::new(0);
        let blocked = vm.activate_checked_hot(a, b, denied, io(), || {
            proposed.set(proposed.get() + 1);
            Outcome::Committed
        });
        assert!(blocked.is_err());
        assert_eq!(proposed.get(), 0);
        let valid = project(r#"fn init() -> int { Io.Println("discarded"); return 1; }
            let staged: int = init(); fn main() {}"#);
        let unknown = vm.activate_checked_hot(a, b, valid.clone(), io(), || panic!("indeterminate host result"));
        assert!(unknown.is_err());
        assert!(vm.activation_quarantined());
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
        assert_eq!(vm.installed_archive_image, Some(a.image));
        assert_eq!(vm.reload_count, 0);
        assert!(vm.host().out.is_empty());
        assert!(vm.run().is_err());
        assert!(vm.run_function(0, "main", Vec::new()).is_err());
        assert!(vm.load(valid.clone(), false).is_err());
        assert!(vm.activate_checked_hot(a, b, valid, io(), || {
            proposed.set(proposed.get() + 1);
            Outcome::Committed
        }).is_err());
        assert_eq!(proposed.get(), 0);
    }

    #[test]
    fn retained_mutable_alias_is_refused_before_initialization_or_commit() {
        let old = project(r#"hot var cells: Rc<bytes> = Rc.New(b"A"); fn main() {}"#);
        let candidate = project(r#"hot var cells: Rc<bytes> = Rc.New(b"X");
            fn edit() -> int { let alias: bytes = cells.Get(); alias[0] = 90; return 1; }
            let staged: int = edit(); fn main() {}"#);
        let allowed = BTreeSet::from(["Rc".into(), "Bytes".into()]);
        let mut vm = Vm::new(BufferHost::new());
        let a = release(1, 41);
        vm.load_for_owned_archive_with_image(
            old.clone(), ReloadPolicy::Archive(Some(allowed.clone())), Some(a.image),
        ).unwrap();
        let alias = vm.globals().values().find_map(|value| {
            let Value::Rc(handle) = value else { return None };
            let pinned = handle.borrow();
            if let Value::Bytes(bytes) = &*pinned { Some(bytes.clone()) } else { None }
        }).expect("checked old alias points at mutable bytes");
        let invoked = Cell::new(false);
        let err = vm.activate_checked_hot(a, release(2, 42), candidate, allowed, || {
            invoked.set(true);
            Outcome::Committed
        }).unwrap_err();
        let LoadFailure::Preflight(diags) = err else { panic!("must reject before evaluation") };
        assert_eq!(diags[0].code.as_deref(), Some("E_PROTECTED_ACTIVATION_HOT_VALUE"));
        assert!(!invoked.get());
        assert_eq!(alias.borrow().as_slice(), b"A");
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
        assert_eq!(vm.installed_archive_image, Some(a.image));
        assert_eq!(vm.reload_count, 0);
    }

    #[test]
    fn legacy_reload_custody_or_pinned_ordinary_replacement_is_refused() {
        let (mut vm, old, a) = owner();
        let next = release(1, 42);
        let watcher = vm.reload_slot();
        let attempted = Cell::new(false);
        assert!(vm.activate_checked_hot(a, next, old.clone(), io(), || {
            attempted.set(true);
            Outcome::Committed
        }).is_err());
        assert!(!attempted.get());
        let publisher = Arc::downgrade(&watcher);
        drop(watcher);
        assert!(vm.activate_checked_hot(a, next, old.clone(), io(), || {
            attempted.set(true);
            Outcome::Committed
        }).is_err());
        assert!(!attempted.get());
        drop(publisher);
        assert_eq!(vm.activate_checked_hot(a, next, old.clone(), io(), || Outcome::Committed).unwrap(),
            Applied::MetadataOnly);
        assert!(vm.load(old.clone(), false).is_err());
        assert!(vm.load(old.clone(), true).is_err());
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
        assert_eq!(vm.protected_sequence, Some(next.sequence));
    }

    #[test]
    fn same_image_commits_higher_metadata_without_reinitializing() {
        let (mut vm, old, a) = owner();
        let proposed = Cell::new(0);
        let repeat = || {
            proposed.set(proposed.get() + 1);
            Outcome::Committed
        };
        assert!(vm.activate_checked_hot(a, a, old.clone(), io(), repeat).is_err());
        assert_eq!(proposed.get(), 0);
        let next = release(1, 42);
        assert_eq!(vm.activate_checked_hot(a, next, old.clone(), io(), repeat).unwrap(), Applied::MetadataOnly);
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
        assert_eq!(vm.reload_count, 0);
        assert_eq!(vm.installed_archive_image, Some(a.image));
        assert!(vm.host().out.is_empty());
        assert_eq!(proposed.get(), 1);
        assert!(vm.activate_checked_hot(a, release(1, 43), old.clone(), io(), repeat).is_err());
        assert_eq!(proposed.get(), 1);
        assert!(vm.activate_checked_hot(next, release(1, 43), old, io(), || Outcome::Indeterminate).is_err());
        assert!(vm.activation_quarantined());
        assert!(vm.run().is_err());
    }
}
