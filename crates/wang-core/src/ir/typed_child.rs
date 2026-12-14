//! Checked, scope-local typed children. None of these keys are a persisted
//! identity; the project is checked afresh when loading a source archive.
use super::{
    executable_body, Body, ContinuationPlan, Inputs, Instruction, MatchPlan, PatternPlan,
    PayloadCase, PayloadLane, ResumeEdge, ResumeRegion, ResumeSlot, Statement, RESUME_SPILLS,
};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{settle_literal, CheckedProject, FnDef, Res};
use crate::types::{IntTy, Type};

/// Temporary, per-compiler semantic boundary. Invalid values must not select
/// the legacy dialect silently. Remove when all ordinary call sites migrate.
pub const TYPED_ASYNC_ENABLED: bool = match option_env!("WANG_P01_TYPED_ASYNC") {
    None => false,
    Some(flag) => match flag.as_bytes() {
        b"" => false,
        b"1" => true,
        _ => panic!("WANG_P01_TYPED_ASYNC must be unset, empty or exactly 1"),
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

mod pipeline;

/// Two of the existing frame words are reserved for the typed delivery.
/// A declaration occupies a word only at cuts where it is live.
pub const MAX_CHILD_SPILLS: usize = RESUME_SPILLS - 2;

/// Neither a fallback value nor a child terminal status is a launch grant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChildPolicy {
    AfterExhaustiveMatch,
}

/// Physical slots reused for a new definition occur in both kill and birth.
/// The edge does not grant an assignment to any surviving definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildEdge {
    pub policy: ChildPolicy,
    pub carry_mask: i64,
    pub kill_mask: i64,
    pub birth_mask: i64,
}

/// The exact lexical definition at a cut. Only the first layout is dense
/// and mirrored by ContinuationPlan::spills; use live_at for a physical slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildLive {
    pub ordinal: usize,
    pub init: ExprId,
    pub binding: String,
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildStart {
    pub producer: ExprId,
    pub target: String,
    pub binding: String,
    pub await_id: ExprId,
    pub(crate) operand: ExprId,
    ordinal: usize,
    await_operand: ExprId,
    match_id: ExprId,
    subject_id: ExprId,
    live: Vec<ChildLive>,
    live_bits: i64,
    after_first: bool,
    trace: std::sync::Arc<pipeline::Trace>,
}

impl ChildStart {
    pub fn ordinal(&self) -> usize { self.ordinal }
    pub fn await_operand(&self) -> ExprId { self.await_operand }
    pub fn match_id(&self) -> ExprId { self.match_id }
    pub fn subject_id(&self) -> ExprId { self.subject_id }

    pub fn live(&self) -> &[ChildLive] { &self.live }
    pub fn live_mask(&self) -> i64 { self.live_bits }

    pub fn live_at(&self, slot: usize) -> Option<&ChildLive> {
        if slot >= MAX_CHILD_SPILLS { return None; }
        let bit = 1i64 << slot;
        if self.live_bits & bit == 0 { return None; }
        self.live.get((self.live_bits & (bit - 1)).count_ones() as usize)
    }

    /// Evaluated once in PC0. Only the read-only live subset may survive.
    pub fn prefix<'a>(&self, body: &'a Body) -> Option<&'a [Instruction]> {
        if self.after_first { return None; }
        self.argument(body)?;
        body.instructions.get(..self.ordinal)
    }

    /// Borrow the original source operand. The resume step starts at the
    /// following instruction and must never execute this launch twice.
    pub fn argument<'a>(&self, body: &'a Body) -> Option<&'a Expr> {
        let Statement::Bind { name, init } = &body.instructions.get(self.ordinal)?.op else {
            return None;
        };
        let ExprKind::Call { args, .. } = &init.kind else {
            return None;
        };
        let [operand] = args.as_slice() else {
            return None;
        };
        (name == &self.binding && init.id == self.producer && operand.id == self.operand
            && self.target.rsplit("::").next().is_some_and(|target| matches!(&init.kind,
                ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Ident(n) if n == target))))
            .then_some(operand)
    }
}

/// Each captured Unit observation binds one PC to one checked operand.
/// A repeat reuses expression IDs, never its previous delivery ticket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitAwait {
    pub binding: String,
    pub await_id: ExprId,
    pub operand: ExprId,
    pub(crate) match_id: ExprId,
    pub(crate) subject_id: ExprId,
}

impl UnitAwait {
    /// Only the checked handoff may register this shape. A channel in
    /// slot two is not another scalar or retained owner.
    pub(crate) fn scoped_owner(worker: &FnDef) -> bool {
        matches!(worker.params.as_slice(), [(_, Type::Task), (_, Type::Arc(owner)), (_, Type::Channel(out))]
            if **owner == Type::Int(IntTy::I64) && **out == Type::Int(IntTy::I64))
    }

    /// The checked source and both backends use one capture/PC certificate.
    /// A target slot is not a statement index: the third site may re-observe
    /// slot zero with a new delivery. Never infer this from handle equality.
    pub(super) fn route(worker: &FnDef, sites: usize) -> Option<&'static [usize]> {
        use Type::Task;
        let owner = |ty: &Type| matches!(ty,Type::Arc(t) if **t == Type::Int(IntTy::I64));
        let channel = |ty: &Type| matches!(ty,Type::Channel(t) if **t == Type::Int(IntTy::I64));
        let scalar = |ty: &Type| ContinuationPlan::slot(ty) == Some(ResumeSlot::Scalar);
        match (sites, worker.params.as_slice()) {
            (1, [(_, Task)] | [(_, Task), (_, Task)]) => Some(&[0]),
            (1, [(_, Task), (_, Task), (_, output)]) if channel(output) => Some(&[0]),
            (1, _) if Self::scoped_owner(worker) => Some(&[0]),
            (1, [(_, Task), (_, handle), rest @ ..])
                if (owner(handle)
                    || matches!(handle, Type::Channel(t) if matches!(**t, Type::Int(IntTy::I32 | IntTy::I64))))
                    && rest.len() <= 2
                    && rest
                        .iter()
                        .enumerate()
                        .all(|(i, (_, ty))| scalar(ty) || (i == 0 && owner(ty))) =>
            {
                Some(&[0])
            }
            (2, [(_, Task), (_, Task), (_, output)]) if channel(output) => Some(&[0, 1]),
            (2, [(_, Task), (_, Task), (_, output), (_, extra)])
                if (channel(output) && owner(extra))
                    || (owner(output) && *extra == Type::Int(IntTy::I64)) =>
            {
                Some(&[0, 1])
            }
            (3, [(_, Task), (_, Task), (_, Task), (_, output)]) if channel(output) => {
                Some(&[0, 1, 2])
            }
            (3, [(_, Task), (_, Task), (_, arc), (_, Type::Bool)]) if owner(arc) => {
                Some(&[0, 1, 0])
            }
            (8, [(_, Task)]) => Some(&[0; 8]),
            _ => None,
        }
    }

    /// The one-capture route is a separate capacity proof, not permission
    /// for arbitrary 4..8-site graphs. Verify the actual transfer prefixes,
    /// including the final projection which never enters a spill slot.
    pub(super) fn valid_spill_profile(project: &CheckedProject, plan: &ContinuationPlan) -> bool {
        if !plan.is_single_target_sequence() {
            return true;
        }
        const ADDED: [usize; 8] = [3, 2, 2, 2, 1, 1, 1, 0];
        if plan.sites.len() != ADDED.len() || plan.spills.len() != RESUME_SPILLS {
            return false;
        }
        let mut first = 0;
        for (site, count) in plan.sites.iter().zip(ADDED) {
            let Some(unit) = plan.unit_site(site.pc) else {
                return false;
            };
            let end = first + count;
            let incoming = (1i64 << first) - 1;
            let outgoing = (1i64 << end) - 1;
            if project.types.get(unit.match_id as usize) != Some(&Type::Bool)
                || site.incoming_mask != incoming
                || site.new_spill_mask != (incoming ^ outgoing)
                || site.outgoing_mask != outgoing
                || site.writeback_mask != 0
            {
                return false;
            }
            let Some(writes) = plan.spills.get(first..end) else {
                return false;
            };
            if let [flag, integers @ ..] = writes {
                if flag.ty != Type::Bool || integers.iter().any(|s| s.ty != Type::Int(IntTy::I32)) {
                    return false;
                }
            }
            first = end;
        }
        first == plan.spills.len()
    }

    fn expression_ids(&self) -> [ExprId; 4] {
        [self.await_id, self.operand, self.match_id, self.subject_id]
    }

    /// Only this exact, payload-free nominal match has no runtime pattern
    /// calls. Its subject and results are still executable and must be walked.
    pub(crate) fn terminal_match<'a>(
        project: &'a CheckedProject,
        module: usize,
        expression: &'a Expr,
    ) -> Option<MatchPlan<'a>> {
        let plan = MatchPlan::checked(expression, &project.resolutions)?;
        if !matches!(project.types.get(plan.subject.id as usize), Some(Type::PayloadEnum(key)) if key == TaskOutcomeCase::UNIT_KEY)
        {
            return None;
        }
        let mut seen = 0u8;
        for arm in plan.arms() {
            let PatternPlan::PayloadCase(case, None) = arm.pattern else {
                return None;
            };
            // Validate all nominal fields without allocating a descriptor
            // per arm when an already-checked VM worker is registered.
            if case.owner_module() != module
                || case.enum_key() != TaskOutcomeCase::UNIT_KEY
                || case.lane() != PayloadLane::Unit
                || case.ordinal() as usize >= TaskOutcomeCase::ALL.len()
            {
                return None;
            }
            let bit = 1 << case.ordinal();
            if arm.guard.is_some() || seen & bit != 0 {
                return None;
            }
            seen |= bit;
        }
        (seen == 0b111).then_some(plan)
    }

    /// Authenticate the entire graph before registration, not just PC1.
    /// Never trust the shape of a mutable copy of a cached checked project.
    pub fn matches(
        &self,
        project: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
    ) -> bool {
        if plan.deadline_start.is_some() {
            // No captured Task slot exists on this route. The owner,
            // producer, delay and terminal arm must be proved together.
            return plan.unit_await.as_ref() == Some(self)
                && project.continuation(&worker.key) == Some(plan)
                && project.async_local_deadline_for(&worker.key)
                    .is_some_and(|d| d.matches_worker(project, worker));
        }
        if !TYPED_ASYNC_ENABLED
            || !worker.is_async
            || worker.ret != Type::Void
            || project.continuation(&worker.key) != Some(plan)
            || !project.may_unwind_fallible_task(&worker.key)
            || plan.unit_await.as_ref() != Some(self)
            // A captured ancestor and a resumed parent share a physical
            // layout, never the right to launch another child.
            || (plan.requires_nested_drain()
                && !project.async_timer_observer_for(&worker.key).is_some_and(|t|t.matches_path(project))
                && !project.owns_nested_worker(&worker.key)
                && !project.async_ancestor_for(&worker.key)
                    .is_some_and(|a| a.child_key() == worker.key.as_str()))
            || plan.child_start.is_some()
            // General loops are still denied. Only a reconstructed typed
            // range can own a repeat, and that proof itself needs a loop.
            || plan.counted_loop.is_some() != plan.is_unit_range()
            || plan.spills.len() > RESUME_SPILLS
            || plan.unit_sites().count() != plan.sites.len()
            || !Self::valid_spill_profile(project, plan)
            || worker.params.len() != plan.slots.len()
            || worker
                .params
                .iter()
                .zip(&plan.slots)
                .any(|((_, ty), slot)| ContinuationPlan::slot(ty) != Some(*slot))
        {
            return false;
        }
        if plan.is_unit_range() {
            return !plan.is_unit_select() && plan.matches_unit_range(project, worker);
        }
        if plan.is_unit_select() {
            return plan.matches_unit_select(project, worker);
        }
        let Some(route) = Self::route(worker, plan.sites.len()) else {
            return false;
        };
        let Ok(Some(body)) = executable_body(project, worker) else {
            return false;
        };
        let mut start = 0;
        let mut spill_count = 0;
        for (index, site) in plan.sites.iter().enumerate() {
            let Some(unit) = plan.unit_site(site.pc) else {
                return false;
            };
            let next = plan.sites.get(index + 1);
            let edge = next.map_or(ResumeEdge::Stop, |s| ResumeEdge::Jump(s.pc));
            let Some(step) = site.instructions(body) else {
                return false;
            };
            let incoming = (1i64 << spill_count) - 1;
            let ids = unit.expression_ids();
            if site.pc.number() != index + 1
                || route.get(index) != Some(&site.task_slot)
                || site.region != ResumeRegion::ROOT
                || site.range.start != start
                || site.alternate_task.is_some()
                || site.edge != edge
                || site.incoming_mask != incoming
                || site.writeback_mask != 0
                || site.await_id != unit.await_id
                || !matches!(worker.params.get(site.task_slot),Some((name, Type::Task)) if name == &unit.binding)
                || ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id))
                || plan
                    .unit_sites()
                    .take(index)
                    .flat_map(Self::expression_ids)
                    .any(|old| ids.contains(&old))
                || !unit.matches_step(project, worker, step)
            {
                return false;
            }
            if next.is_some() {
                // Skip the nominal binding *only*. The projected bool is
                // the first real spill and owned clones keep their own bit.
                for ins in &step[1..] {
                    match &ins.op {
                        Statement::Evaluate(_) => continue,
                        Statement::Bind { name, init } => {
                            let Some(spill) = plan.spills.get(spill_count) else {
                                return false;
                            };
                            let Some(ty) = project.types.get(init.id as usize) else {
                                return false;
                            };
                            if spill.mutable
                                || spill.region != ResumeRegion::ROOT
                                || name != &spill.binding
                                || (ty != &spill.ty && settle_literal(ty.clone()) != spill.ty)
                            {
                                return false;
                            }
                            match ContinuationPlan::slot(&spill.ty) {
                                Some(ResumeSlot::Scalar) => {}
                                Some(ResumeSlot::RetainedArc)
                                    if ContinuationPlan::clones_capture(
                                        project, worker, init, &spill.ty,
                                    ) => {}
                                _ => return false,
                            }
                            spill_count += 1;
                        }
                        _ => return false,
                    }
                }
            }
            let outgoing = (1i64 << spill_count) - 1;
            if site.new_spill_mask != (outgoing ^ incoming) || site.outgoing_mask != outgoing {
                return false;
            }
            start = site.range.end;
        }
        start == body.instructions.len() && spill_count == plan.spills.len()
    }

    pub(super) fn matches_step(
        &self,
        project: &CheckedProject,
        worker: &FnDef,
        step: &[Instruction],
    ) -> bool {
        let Some(Statement::Bind { init, name }) = step.first().map(|ins| &ins.op) else {
            return false;
        };
        let Some(Statement::Bind { init: matched, .. }) = step.get(1).map(|ins| &ins.op) else {
            return false;
        };
        if matched.id != self.match_id
            || !Self::terminal_match(project, worker.module, matched).is_some_and(|proof| {
                proof.subject.id == self.subject_id
                    && matches!(&proof.subject.kind, ExprKind::Ident(n) if n == name)
            })
        {
            return false;
        }
        let Some(Res::Compute { op }) = project.resolutions.get(init.id as usize) else {
            return false;
        };
        init.id == self.await_id
            && matches!(project.types.get(init.id as usize), Some(Type::PayloadEnum(key)) if key == TaskOutcomeCase::UNIT_KEY)
            && matches!(op.bind(init), Ok(Inputs::AwaitUnit(task)) if task.id == self.operand
                && (matches!(&task.kind, ExprKind::Ident(name) if *name == self.binding)
                    || (matches!(&task.kind, ExprKind::Match { .. })
                        && ContinuationPlan::unit_selector_candidate(worker) == Some(task.id)
                        && worker.params[1].0 == self.binding))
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
