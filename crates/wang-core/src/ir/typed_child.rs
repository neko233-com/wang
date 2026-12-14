//! One checked, scope-local typed child. None of these keys are a persisted
//! identity; the project is checked afresh when loading a source archive.
use super::{
    executable_body, Body, ContinuationPlan, Inputs, PayloadCase, PayloadLane, ResumeEdge,
    ResumePc, ResumeRegion, ResumeSlot, Statement,
};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::types::Type;

/// Temporary, per-compiler semantic boundary. Invalid values must not select
/// the legacy dialect silently. Remove when all ordinary call sites migrate.
pub const TYPED_ASYNC_ENABLED: bool = match option_env!("WANG_P01_TYPED_ASYNC") {
    None => false,
    Some(flag) => match flag.as_bytes() {
        b"1" => true,
        _ => panic!("WANG_P01_TYPED_ASYNC must be unset or exactly 1"),
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncOutput {
    Unit,
    Int32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncStart {
    pub target: String,
    pub result: AsyncOutput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildStart {
    pub producer: ExprId,
    pub target: String,
    pub binding: String,
    pub await_id: ExprId,
    pub(crate) operand: ExprId,
}

impl ChildStart {
    /// Borrow the original source operand. The resume step starts at the
    /// following instruction and must never execute this launch twice.
    pub fn argument<'a>(&self, body: &'a Body) -> Option<&'a Expr> {
        let Statement::Bind { name, init } = &body.instructions.first()?.op else {
            return None;
        };
        let ExprKind::Call { args, .. } = &init.kind else {
            return None;
        };
        let [operand] = args.as_slice() else {
            return None;
        };
        (name == &self.binding && init.id == self.producer && operand.id == self.operand)
            .then_some(operand)
    }
}

/// A captured Unit task is neither a deadline created in a start step nor
/// a child producing an int32. This proof binds its first and only resume
/// to the same checked local in both backends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitAwait {
    pub binding: String,
    pub await_id: ExprId,
    pub operand: ExprId,
}

impl UnitAwait {
    pub fn matches(
        &self,
        project: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
    ) -> bool {
        let [site] = plan.sites.as_slice() else {
            return false;
        };
        if !TYPED_ASYNC_ENABLED
            || !worker.is_async
            || worker.ret != Type::Void
            || project.continuation(&worker.key) != Some(plan)
            || !project.may_unwind_fallible_task(&worker.key)
            || plan.unit_await.as_ref() != Some(self)
            || plan.child_start.is_some()
            || plan.deadline_start.is_some()
            || plan.counted_loop.is_some()
            || !plan.spills.is_empty()
            || site.pc != ResumePc::FIRST
            || site.task_slot != 0
            || site.alternate_task.is_some()
            || site.edge != ResumeEdge::Stop
            || site.region != ResumeRegion::ROOT
            || site.await_id != self.await_id
            || site.incoming_mask | site.new_spill_mask | site.writeback_mask | site.outgoing_mask
                != 0
            || !matches!(worker.params.first(),Some((name,Type::Task)) if name == &self.binding)
            || !matches!(
                plan.slots.as_slice(),
                [ResumeSlot::Task, ResumeSlot::Channel]
                    | [
                        ResumeSlot::Task,
                        ResumeSlot::Channel,
                        ResumeSlot::RetainedArc
                    ]
            )
            || worker.params.len() != plan.slots.len()
            || worker
                .params
                .iter()
                .zip(&plan.slots)
                .any(|((_, ty), slot)| ContinuationPlan::slot(ty) != Some(*slot))
        {
            return false;
        }
        let Ok(Some(body)) = executable_body(project, worker) else {
            return false;
        };
        let Some(step) = site.instructions(body) else {
            return false;
        };
        if step.len() != body.instructions.len() {
            return false;
        }
        let Some(Statement::Bind { init, .. }) = step.first().map(|ins| &ins.op) else {
            return false;
        };
        let Some(Res::Compute { op }) = project.resolutions.get(init.id as usize) else {
            return false;
        };
        init.id == self.await_id
            && matches!(project.types.get(init.id as usize), Some(Type::PayloadEnum(key)) if key == TaskOutcomeCase::UNIT_KEY)
            && matches!(op.bind(init), Ok(Inputs::AwaitUnit(task)) if task.id == self.operand
                && matches!(&task.kind, ExprKind::Ident(name) if *name == self.binding)
                && matches!(project.resolutions.get(task.id as usize), Some(Res::None))
                && project.types.get(task.id as usize) == Some(&Type::Task))
    }
}

/// A private nominal family, not a user-declared enum with similar names.
/// There is deliberately no pending or protocol-error payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskOutcomeCase {
    Ready,
    Cancelled,
    Failed,
}

impl TaskOutcomeCase {
    pub(crate) const KEY: &'static str = "@TaskOutcome<int32>";
    pub(crate) const UNIT_KEY: &'static str = "@TaskOutcome<unit>";

    pub(crate) fn is_key(key: &str) -> bool {
        matches!(key, Self::KEY | Self::UNIT_KEY)
    }
    pub(crate) const ALL: [Self; 3] = [Self::Ready, Self::Cancelled, Self::Failed];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Cancelled => "Cancelled",
            Self::Failed => "Failed",
        }
    }

    pub fn descriptor(self, module: usize) -> PayloadCase {
        self.for_lane(module, Self::KEY, PayloadLane::Int32)
    }

    pub fn unit_descriptor(self, module: usize) -> PayloadCase {
        self.for_lane(module, Self::UNIT_KEY, PayloadLane::Unit)
    }

    fn for_lane(self, module: usize, key: &str, ready: PayloadLane) -> PayloadCase {
        let (ordinal, lane) = match self {
            Self::Ready => (0, ready),
            Self::Cancelled => (1, PayloadLane::Unit),
            Self::Failed => (2, PayloadLane::Unit),
        };
        PayloadCase::new(module, key, ordinal, lane).expect("closed three-case task outcome")
    }
}
