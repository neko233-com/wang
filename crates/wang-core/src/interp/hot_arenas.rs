use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use super::{Host, PublicationPhase, RuntimeError, Span, Value, Vm};
use crate::value::ArenaBox;

type Frame = RefCell<ArenaBox>;

/// Local to one preserving initialization. A Weak keeps the allocation identity
/// unique until the ledger is dropped, without keeping the frame or slots alive.
#[derive(Default)]
pub(super) struct CandidateArenas(HashMap<*const Frame, Weak<Frame>>);

impl<H: Host> Vm<H> {
    pub(crate) fn begin_arena(&mut self) -> Value {
        let value = Value::arena();
        if let (Some(owned), Value::Arena(arena)) = (&mut self.candidate_arenas, &value) {
            owned.0.insert(Rc::as_ptr(arena), Rc::downgrade(arena));
        }
        value
    }

    pub(crate) fn require_candidate_arena(
        &self,
        frame: *const RefCell<ArenaBox>,
        operation: &'static str,
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        if self.publication_phase != PublicationPhase::HotInitialization
            || self.candidate_arenas.as_ref().is_some_and(|owned| owned.0.contains_key(&frame))
        {
            return Ok(());
        }
        Err(RuntimeError::new(
            module,
            span,
            format!("cannot call `{operation}` on an arena not created by this uncommitted hot initializer; call it after the replacement is installed"),
        ).with_code("E_HOT_RELOAD_UNCOMMITTED_ARENA"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::BufferHost;

    #[test]
    fn guard_requires_exact_candidate_frame_before_any_slot_access() {
        let mut vm = Vm::new(BufferHost::new());
        let Value::Arena(inherited) = vm.begin_arena() else { unreachable!() };
        let unproved_ref = Rc::downgrade(&inherited);
        let span = Span::new(12, 25);

        // The pure admission check does not borrow the frame or access a slot.
        vm.publication_phase = PublicationPhase::HotInitialization;
        assert!(vm.require_candidate_arena(Rc::as_ptr(&inherited), "Arena.Alloc", 0, span).is_err());
        vm.candidate_arenas = Some(CandidateArenas::default());
        let Value::Arena(minted) = vm.begin_arena() else { unreachable!() };
        let candidate_ref = Rc::downgrade(&minted);
        for (operation, denied, allowed) in [
            ("Arena.Alloc", Rc::as_ptr(&inherited), Rc::as_ptr(&minted)),
            ("Arena.End", Rc::as_ptr(&inherited), Rc::as_ptr(&minted)),
            ("ArenaRef.Get", unproved_ref.as_ptr(), candidate_ref.as_ptr()),
        ] {
            let failure = vm.require_candidate_arena(denied, operation, 4, span).unwrap_err();
            assert_eq!(failure.diagnostic_code, Some("E_HOT_RELOAD_UNCOMMITTED_ARENA"));
            assert_eq!((failure.module, failure.span), (4, span));
            assert!(failure.message.contains(operation));
            vm.require_candidate_arena(allowed, operation, 4, span).unwrap();
        }
    }

    #[test]
    fn evidence_does_not_retain_frames_or_admit_a_previous_candidate() {
        let mut vm = Vm::new(BufferHost::new());
        vm.publication_phase = PublicationPhase::HotInitialization;
        vm.candidate_arenas = Some(CandidateArenas::default());
        let Value::Arena(kept) = vm.begin_arena() else { unreachable!() };
        let Value::Arena(short_lived) = vm.begin_arena() else { unreachable!() };
        let weak = Rc::downgrade(&short_lived);
        assert_eq!(Rc::strong_count(&short_lived), 1);
        assert_eq!(Rc::weak_count(&kept), 1);
        drop(short_lived);
        assert!(weak.upgrade().is_none());

        vm.candidate_arenas = None;
        vm.publication_phase = PublicationPhase::Idle;
        assert_eq!(Rc::weak_count(&kept), 0);
        let span = Span::default();
        vm.require_candidate_arena(Rc::as_ptr(&kept), "Arena.Alloc", 0, span).unwrap();

        vm.publication_phase = PublicationPhase::HotInitialization;
        vm.candidate_arenas = Some(CandidateArenas::default());
        assert!(vm.require_candidate_arena(Rc::as_ptr(&kept), "Arena.Alloc", 0, span).is_err());
    }
}
