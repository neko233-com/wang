//! Linear, two-generation observer. While parked, the child owns the
//! registration and the lease holds only a weak back edge. Once claimed,
//! keep the actual terminal pinned until commit or terminal disposal.
use super::{CheckedProject, ChildSnapshot, ResumeJob, Scheduler, SendValue};
use crate::{
    ast::ExprId,
    builtins::{self, ResumeJoin, TaskCancellation, TaskSlot},
    ir::{ChildPolicy, ResumeEdge, ResumePc, MAX_CHILD_SPILLS, TYPED_ASYNC_ENABLED},
};
use std::sync::{Arc, Weak};

enum Phase {
    Parked,
    Claimed(Arc<TaskSlot>, ResumeJoin),
    Closed(Arc<TaskSlot>),
}

pub(crate) struct SerialLease {
    pool: Weak<Scheduler>,
    project: Weak<CheckedProject>,
    owner: i64,
    cancel: Weak<TaskCancellation>,
    child: i64,
    target: Weak<TaskSlot>,
    pc: ResumePc,
    epoch: usize,
    await_id: ExprId,
    phase: Phase,
}

impl SerialLease {
    #[cfg(all(
        test,
        target_os = "windows",
        target_arch = "x86_64",
        target_env = "msvc"
    ))]
    pub(super) fn probe_claim(&self, child: i64, epoch: usize) -> Weak<TaskSlot> {
        assert_eq!(self.child, child);
        assert_eq!(self.epoch, epoch);
        let Phase::Claimed(pin, _) = &self.phase else {
            panic!("not a live claim")
        };
        Arc::downgrade(pin)
    }

    #[cfg(all(
        test,
        target_os = "windows",
        target_arch = "x86_64",
        target_env = "msvc"
    ))]
    pub(super) fn probe_child(&self) -> i64 {
        self.child
    }

    pub(super) fn claim(
        &mut self,
        target: &Weak<TaskSlot>,
        result: ResumeJoin,
        parent: &Arc<TaskCancellation>,
    ) -> bool {
        if !matches!(self.phase, Phase::Parked) || !self.target.ptr_eq(target) {
            return false;
        }
        let Some(pin) = target.upgrade() else {
            return false;
        };
        if !builtins::serial_terminal(self.child, &pin, parent, result) {
            return false;
        }
        self.phase = Phase::Claimed(pin, result);
        true
    }

    fn bound(
        &self,
        pool: &Arc<Scheduler>,
        project: &Arc<CheckedProject>,
        owner: i64,
        cancel: &Arc<TaskCancellation>,
        pc: ResumePc,
        id: ExprId,
    ) -> bool {
        self.owner == owner
            && self.pc == pc
            && self.epoch == pc.number()
            && self.await_id == id
            && self.cancel.ptr_eq(&Arc::downgrade(cancel))
            && self.pool.ptr_eq(&Arc::downgrade(pool))
            && self.project.ptr_eq(&Arc::downgrade(project))
    }

    // Consume the actual delivery exactly once, independent of the scalar
    // selected by the subsequent match. This does NOT permit a launch.
    pub(crate) fn consume(
        &mut self,
        pool: &Arc<Scheduler>,
        project: &Arc<CheckedProject>,
        owner: i64,
        cancel: &Arc<TaskCancellation>,
        pc: ResumePc,
        id: ExprId,
        result: ResumeJoin,
    ) -> bool {
        let Phase::Claimed(pin, delivered) = &self.phase else {
            return false;
        };
        if *delivered != result || !self.bound(pool, project, owner, cancel, pc, id) {
            return false;
        }
        self.phase = Phase::Closed(pin.clone());
        true
    }

    fn spent(&self, frame: &ResumeJob, id: ExprId) -> bool {
        self.bound(
            &frame.ticket.0,
            &frame.program,
            frame.id,
            &frame.cancel,
            frame.pc,
            id,
        ) && matches!(&self.phase, Phase::Closed(pin) if self.target.ptr_eq(&Arc::downgrade(pin)))
    }
}

impl ResumeJob {
    pub(super) fn serial_start(&self) -> bool {
        TYPED_ASYNC_ENABLED
            && self
                .program
                .continuation(&format!("m{}::{}", self.module, self.name))
                .is_some_and(|plan| plan.child_start.is_some() && plan.sites.len() == 2)
    }

    // Both serial starts use this gate, NEVER the single-site dispatch-first
    // path. The old registration is already spent; no shared lock spans
    // evaluation, lowering, table lookup, wait registration or dispatch.
    pub(super) fn start_serial(
        mut self: Box<Self>,
        to: ResumePc,
        module: usize,
        name: String,
        argument: i32,
        snapshot: ChildSnapshot,
    ) {
        let pool = self.ticket.0.clone();
        let program = self.program.clone();
        let owner = self.id;
        let cancel = self.cancel.clone();
        let committed = (|| {
            if !TYPED_ASYNC_ENABLED || self.pc != ResumePc::FIRST || cancel.is_cancelled() {
                return None;
            }
            let key = format!("m{}::{}", self.module, self.name);
            let plan = program.continuation(&key)?;
            let [first, second] = plan.sites.as_slice() else {
                return None;
            };
            let a = plan.child_site(first.pc)?;
            let b = plan.child_site(second.pc)?;
            let edge = plan.child_edge(first.pc, second.pc)?;
            let child = plan.child_site(to)?;
            let target = program.functions.get(&child.target)?;
            let start = program.async_start(child.producer)?;
            if first.pc != self.pc
                || second.pc.number() != 2
                || first.edge != ResumeEdge::Jump(second.pc)
                || second.edge != ResumeEdge::Stop
                || edge.policy != ChildPolicy::AfterExhaustiveMatch
                || edge.carry_mask & (edge.birth_mask | edge.kill_mask) != 0
                || a.live_mask() != (edge.carry_mask | edge.kill_mask)
                || b.live_mask() != (edge.carry_mask | edge.birth_mask)
                || a.await_id == b.await_id
                || !child.matches(&program, program.functions.get(&key)?, plan)
                || target.module != module
                || target.name != name
                || start.target != child.target
                || start.result != crate::ir::AsyncOutput::Int32
                || !program.is_async_producer(&child.target)
            {
                return None;
            }
            let first_start = to == first.pc;
            let carry = if first_start {
                if self.spills.iter().any(Option::is_some) {
                    return None;
                }
                0
            } else {
                if to != second.pc
                    || !ChildSnapshot::valid(a, &self.spills)
                    || (0..MAX_CHILD_SPILLS)
                        .any(|i| edge.carry_mask & (1 << i) != 0 && a.live_at(i) != b.live_at(i))
                {
                    return None;
                }
                edge.carry_mask
            };
            // Read the entire new layout before overwriting even one slot.
            let staged = snapshot.stage(&self, child, carry)?;
            // The original frame admission spans both epochs. Reserve a
            // distinct child outside the task gate; if the commit aborts
            // this reservation rolls back after the lock is released.
            let admission = self.reserve_child().ok()?;
            let (id, target, flag) = builtins::commit_serial_child(owner, &cancel, pool.identity(), |id, target| {
                let epoch = match &self.serial {
                    None if first_start => 1,
                    Some(old) if !first_start && old.spent(&self, a.await_id) => old.epoch + 1,
                    _ => return false,
                };
                if epoch != to.number() {
                    return false;
                }
                let lease = SerialLease {
                    pool: Arc::downgrade(&pool),
                    project: Arc::downgrade(&program),
                    owner,
                    cancel: Arc::downgrade(&cancel),
                    child: id,
                    target: Arc::downgrade(target),
                    pc: to,
                    epoch,
                    await_id: child.await_id,
                    phase: Phase::Parked,
                };
                self.spills = staged;
                self.pc = to;
                self.serial = Some(Box::new(lease)); // retire the terminal pin under the same gate
                true
            })?;
            Some((id, target, flag, admission))
        })();
        let Some((id, target, flag, admission)) = committed else {
            self.discard(!cancel.is_cancelled());
            return;
        };
        let child = pool.prepare_member(
            program,
            module,
            name,
            [Some(SendValue::Int(i64::from(argument))), None, None, None],
            std::array::from_fn(|_| None),
            id,
            flag,
            admission,
        );
        // Even capacity failure owns a real child and a real publication.
        // Any cancellation after commit follows this same child link.
        builtins::register_resume(target, owner, self);
        match child {
            Ok(child) => child.begin(),
            Err(guard) => {
                builtins::task_mark_failed(id);
                builtins::task_finish(id);
                drop(guard);
            }
        }
    }
}
