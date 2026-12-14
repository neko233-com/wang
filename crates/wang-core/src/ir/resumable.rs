//! Checked shape of the bounded Task-join machine. Not a persisted frame ABI.
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use crate::{
    ast::{BinOp, Expr, ExprId, ExprKind, Stmt, StrSeg, UnOp},
    checker::{settle_literal, CheckedProject, FnDef, Res},
    types::Type,
};

use super::{
    executable_body, Body, Call, CallTarget, Inputs, Instruction, Integer, Jump, LoopId, MatchPlan,
    PatternPlan, Place, Statement,
};

mod selection;
pub(in crate::ir) use selection::TimerStep;

pub const RESUME_SLOTS: usize = 4;
pub const RESUME_SPILLS: usize = 12;
pub const MAX_RESUME_SITES: usize = 8;
pub const MAX_RESUMABLE_TASKS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeSlot {
    Scalar,
    Task,
    Channel,
    RetainedArc,
}

/// A one-based resolved wait position. The private start node is not a ResumePc.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResumePc(u8);

impl ResumePc {
    pub const FIRST: Self = Self(1);
    pub const fn number(self) -> usize {
        self.0 as usize
    }
    fn from_index(index: usize) -> Option<Self> {
        (index < MAX_RESUME_SITES).then(|| Self((index + 1) as u8))
    }
}

const MAX_RESUME_DEPTH: usize = 2;
pub const MAX_RESUME_TRIPS: i64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ResumePathPart {
    Arm { branch: usize, truth: bool },
    Range(usize),
}

/// A lexical path through checked branches, relative to the function body.
/// It is independent of the PC's order in the continuation graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResumeRegion([Option<ResumePathPart>; MAX_RESUME_DEPTH]);

impl ResumeRegion {
    pub const ROOT: Self = Self([None; MAX_RESUME_DEPTH]);

    pub fn depth(self) -> usize {
        self.0.iter().flatten().count()
    }

    fn arm(self, branch: usize, truth: bool) -> Result<Self, String> {
        let mut path = self.0;
        *path
            .get_mut(self.depth())
            .ok_or("at most two nested lexical suspension levels are allowed")? =
            Some(ResumePathPart::Arm { branch, truth });
        Ok(Self(path))
    }

    fn range(ordinal: usize) -> Self {
        let mut region = Self::ROOT;
        region.0[0] = Some(ResumePathPart::Range(ordinal));
        region
    }

    fn contains(self, region: Self) -> bool {
        let depth = self.depth();
        self.0[..depth] == region.0[..depth]
    }

    fn source(self, outer: &crate::ast::Block) -> Option<&crate::ast::Block> {
        self.0
            .into_iter()
            .flatten()
            .try_fold(outer, |body, part| match part {
                ResumePathPart::Arm { branch, truth } => match body.stmts.get(branch)? {
                    Stmt::If {
                        then_block,
                        else_block: Some(else_block),
                        ..
                    } => Some(if truth { then_block } else { else_block }),
                    _ => None,
                },
                ResumePathPart::Range(ordinal) => match body.stmts.get(ordinal)? {
                    Stmt::For { body, .. } => Some(body),
                    _ => None,
                },
            })
    }

    fn lowered(self, outer: &Body) -> Option<&Body> {
        self.0
            .into_iter()
            .flatten()
            .try_fold(outer, |body, part| match part {
                ResumePathPart::Arm { branch, truth } => match &body.instructions.get(branch)?.op {
                    Statement::Branch {
                        if_true,
                        if_false: Some(if_false),
                        ..
                    } => Some(if truth { if_true } else { if_false }),
                    _ => None,
                },
                ResumePathPart::Range(ordinal) => match &body.instructions.get(ordinal)?.op {
                    Statement::Range { body, .. } => Some(body),
                    _ => None,
                },
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeEdge {
    Stop,
    Jump(ResumePc),
    Repeat {
        again: ResumePc,
        exit: ResumePc,
    },
    Select {
        branch: usize,
        on_true: ResumePc,
        on_false: ResumePc,
    },
}

impl ResumeEdge {
    pub fn permits(self, next: ResumePc) -> bool {
        self.targets().any(|target| target == next)
    }

    fn targets(self) -> impl Iterator<Item = ResumePc> {
        match self {
            Self::Stop => [None, None],
            Self::Jump(pc) => [Some(pc), None],
            Self::Repeat { again, exit } => [Some(again), Some(exit)],
            Self::Select {
                on_true, on_false, ..
            } => [Some(on_true), Some(on_false)],
        }
        .into_iter()
        .flatten()
    }
}

/// Immutable proof over the signed 0..N induction domain. Bit i chooses
/// this authenticated capture in logical iteration i; zero selects the primary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlternateTask {
    pub slot: usize,
    pub iterations: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumeSite {
    pub pc: ResumePc,
    pub await_id: ExprId,
    pub task_slot: usize,
    pub alternate_task: Option<AlternateTask>,
    pub edge: ResumeEdge,
    pub incoming_mask: i64,
    pub new_spill_mask: i64,
    pub writeback_mask: i64,
    pub outgoing_mask: i64,
    pub region: ResumeRegion,
    pub(super) range: Range<usize>,
}

impl ResumeSite {
    pub fn instructions<'a>(&self, outer: &'a Body) -> Option<&'a [Instruction]> {
        self.region
            .lowered(outer)?
            .instructions
            .get(self.range.clone())
    }

    /// Authenticate the transfer against the exact checked range, not the
    /// source spelling or the position of a later continuation.
    pub fn loop_break_target(&self, outer: &Body, ordinal: usize) -> Option<LoopId> {
        let [Some(ResumePathPart::Range(range)), None] = self.region.0 else {
            return None;
        };
        let Statement::Range { id, .. } = &outer.instructions.get(range)?.op else {
            return None;
        };
        let Statement::Branch {
            if_true,
            if_false: None,
            ..
        } = &self.instructions(outer)?.get(ordinal)?.op
        else {
            return None;
        };
        let [Instruction {
            op: Statement::Jump(Jump::Break(target)),
            ..
        }] = if_true.instructions.as_ref()
        else {
            return None;
        };
        (*target == *id).then_some(*id)
    }

    pub fn condition<'a>(&self, outer: &'a Body, branch: usize) -> Option<&'a Expr> {
        let body = self.region.lowered(outer)?;
        match &body.instructions.get(branch)?.op {
            Statement::Branch {
                condition,
                if_false: Some(_),
                ..
            } => Some(condition),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spill {
    pub binding: String,
    pub ty: Type,
    pub region: ResumeRegion,
    pub mutable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumeLoop {
    pub initializer: ResumePc,
    pub slot: usize,
    pub trips: i64,
    pub break_at: Option<usize>,
}

/// The private descriptor for the one locally produced deadline. Old plans
/// never set this bit and keep their existing capture selectors and edges.
pub const RESUME_PRODUCED_DEADLINE: i64 = 1 << 38;
/// A checked local int32 child, never a captured Task or timer selector.
pub const RESUME_PRODUCED_I32: i64 = 1 << 39;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeadlineStart {
    pub producer: ExprId,
    pub binding: String,
    ordinal: usize,
    operand: ExprId,
}

impl DeadlineStart {
    pub fn prefix<'a>(&self, body: &'a Body) -> Option<&'a [Instruction]> {
        body.instructions.get(..self.ordinal)
    }

    pub fn delay<'a>(&self, body: &'a Body) -> Option<&'a Expr> {
        let Statement::Bind { name, init } = &body.instructions.get(self.ordinal)?.op else {
            return None;
        };
        let ExprKind::Call { args, .. } = &init.kind else { return None };
        let [delay] = args.as_slice() else { return None };
        (name == &self.binding && init.id == self.producer && delay.id == self.operand).then_some(delay)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContinuationPlan {
    pub sites: Vec<ResumeSite>,
    pub slots: Vec<ResumeSlot>,
    pub spills: Vec<Spill>,
    pub counted_loop: Option<ResumeLoop>,
    pub deadline_start: Option<DeadlineStart>,
    pub child_start: Option<super::ChildStart>,
    // Only two serial sites can carry this edge. Never a captured Task.
    serial_child: Option<Box<(super::ChildEdge, super::ChildStart)>>,
    pub unit_await: Option<super::UnitAwait>,
    unit_tail: Vec<super::UnitAwait>,
    // Ordered truth arms and condition identity are not in packed_edges.
    unit_select: Option<Box<selection::UnitSelect>>,
    unit_graph: Option<Box<selection::UnitGraph>>,
    unit_nested: Option<Box<selection::NestedGraph>>,
    unit_range: Option<Box<selection::UnitRange>>,
}

fn scalar(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_)
    )
}

fn integer(ty: &Type) -> bool {
    matches!(ty, Type::Int(_) | Type::UInt(_))
}

impl ContinuationPlan {
    pub fn site(&self, pc: ResumePc) -> Option<&ResumeSite> {
        self.sites.get(pc.number() - 1)
    }

    pub(crate) fn child_sites(&self) -> impl Iterator<Item = &super::ChildStart> {
        self.child_start.iter().chain(self.serial_child.iter().map(|pair| &pair.1))
    }

    pub fn child_site(&self, pc: ResumePc) -> Option<&super::ChildStart> {
        let first = self.child_start.as_ref()?;
        let child = match pc.number() {
            1 => first,
            2 => &self.serial_child.as_ref()?.1,
            _ => return None,
        };
        let site = self.site(pc)?;
        (site.pc == pc && site.await_id == child.await_id).then_some(child)
    }

    pub fn child_edge(&self, from: ResumePc, to: ResumePc) -> Option<&super::ChildEdge> {
        if from != ResumePc::FIRST || to.number() != 2 || self.sites.len() != 2 {
            return None;
        }
        self.child_site(from)?;
        self.child_site(to)?;
        (self.site(from)?.edge == ResumeEdge::Jump(to) && self.site(to)?.edge == ResumeEdge::Stop)
            .then_some(&self.serial_child.as_ref()?.0)
    }

    /// A missing projection on a typed graph is invalid, never a legacy Join.
    pub fn unit_site(&self, pc: ResumePc) -> Option<&super::UnitAwait> {
        let first = self.unit_await.as_ref()?;
        if pc == ResumePc::FIRST { Some(first) } else { self.unit_tail.get(pc.number().checked_sub(2)?) }
    }

    pub(crate) fn is_single_target_sequence(&self) -> bool {
        self.unit_await.is_some() && self.slots == [ResumeSlot::Task]
            && self.sites.len() == MAX_RESUME_SITES
    }

    /// Neither one-site role admits a standalone Unit start. The second
    /// Task is a child operand, not a second suspension as in a B1 pair.
    pub(crate) fn requires_nested_drain(&self) -> bool {
        use ResumeSlot::{Channel, Task};
        self.unit_await.is_some() && self.sites.len() == 1
            && matches!(self.slots.as_slice(), [Task] | [Task, Task] | [Task, Task, Channel])
    }

    pub(crate) fn unit_sites(&self) -> impl Iterator<Item = &super::UnitAwait> {
        self.unit_await.iter().chain(self.unit_tail.iter())
    }

    pub(crate) fn select_task_slot(&self, pc: ResumePc, budget: i64) -> Option<usize> {
        if self.deadline_start.is_some() || self.child_start.is_some() { return None; }
        let site = self.site(pc)?;
        let Some(alternate) = site.alternate_task else {
            return Some(site.task_slot);
        };
        let trips = self.counted_loop.as_ref()?.trips;
        if !(0..trips).contains(&budget) {
            return None;
        }
        let iteration = trips - 1 - budget;
        Some(if alternate.iterations & (1 << iteration) != 0 {
            alternate.slot
        } else {
            site.task_slot
        })
    }

    /// Immutable 8×8 adjacency mask. The scheduler must never register a
    /// PC not permitted by the generated step's checked outgoing edges.
    pub fn packed_edges(&self) -> i64 {
        let mut edges = 0;
        for site in &self.sites {
            for target in site.edge.targets() {
                edges |= 1i64 << ((site.pc.number() - 1) * MAX_RESUME_SITES + target.number() - 1);
            }
        }
        edges
    }

    /// Bits 0..16 select captured targets; then four authentication bits,
    /// four trip-bound bits, four alternate-PC bits, two alternate-slot bits
    /// and eight alternate-iteration bits. Zero schedule retains the existing
    /// parity descriptor. Bit 38 alone selects a produced deadline, bit 39
    /// alone a produced int32 child. Higher bits are reserved.
    pub fn packed_targets(&self) -> i64 {
        if self.deadline_start.is_some() { return RESUME_PRODUCED_DEADLINE; }
        if self.child_start.is_some() { return RESUME_PRODUCED_I32; }
        let mask = self.slots.iter().enumerate().fold(0, |bits, (slot, kind)| {
            bits | (i64::from(*kind == ResumeSlot::Task) << slot)
        });
        let trips = self.counted_loop.as_ref().map_or(0, |loop_| loop_.trips);
        let metadata = (mask | (trips << RESUME_SLOTS)) << (2 * MAX_RESUME_SITES);
        let selector = self
            .sites
            .iter()
            .find_map(|site| {
                site.alternate_task.map(|alternate| {
                    let parity = 0xaa & ((1i64 << trips) - 1);
                    let schedule = i64::from(alternate.iterations);
                    let explicit = if schedule == parity { 0 } else { schedule };
                    ((site.pc.number() as i64) << 24)
                        | ((alternate.slot as i64) << 28)
                        | (explicit << 30)
                })
            })
            .unwrap_or(0);
        self.sites.iter().fold(metadata | selector, |bits, site| {
            bits | (site.task_slot as i64) << (2 * (site.pc.number() - 1))
        })
    }

    pub(crate) fn check(project: &CheckedProject, worker: &FnDef) -> Result<Self, String> {
        let body = worker.body.as_ref().ok_or("worker has no body")?;
        let slot_types = worker
            .params
            .iter()
            .map(|(_, ty)| {
                Self::slot(ty).ok_or_else(|| format!("unsupported resumable capture type {ty}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if slot_types.len() > RESUME_SLOTS {
            return Err("resumable capture exceeds fixed slots".into());
        }
        if let Some(plan) = Self::local_deadline(project, worker, &slot_types, None)? {
            return Ok(plan);
        }
        let mut sites = Vec::new();
        let mut loop_proof = None;
        Self::build_region(
            project,
            worker,
            &mut sites,
            body,
            ResumeRegion::ROOT,
            &mut loop_proof,
        )?;

        Self::finish_regions(project, worker, slot_types, sites, loop_proof, Vec::new())
    }

    // Both direct Unit observers and explicit Join workers share the same
    // spill ordering, initialization masks, ownership and edge validation.
    fn finish_regions(
        project: &CheckedProject,
        worker: &FnDef,
        slot_types: Vec<ResumeSlot>,
        mut sites: Vec<ResumeSite>,
        loop_proof: Option<(ResumeLoop, Spill)>,
        units: Vec<super::UnitAwait>,
    ) -> Result<Self, String> {
        let body = worker.body.as_ref().ok_or("missing checked body")?;
        let regions = sites.iter().map(|site| site.region).collect::<Vec<_>>();
        let mut spills = Vec::new();
        let counted_loop = loop_proof.map(|(proof, counter)| {
            spills.push(counter);
            proof
        });
        let mut names = BTreeMap::from([(
            ResumeRegion::ROOT,
            worker
                .params
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<BTreeSet<_>>(),
        )]);
        let checked_loop = if let Some(loop_) = &counted_loop {
            let checked = executable_body(project, worker)
                .map_err(|error| error.to_string())?
                .ok_or("missing checked resumable loop body")?;
            if let Some(ordinal) = loop_.break_at {
                let repeat = sites
                    .iter()
                    .find(|site| matches!(site.edge, ResumeEdge::Repeat { .. }))
                    .ok_or("missing checked loop repeat")?;
                if repeat.loop_break_target(checked, ordinal).is_none() {
                    return Err("guarded break does not target the checked resumable range".into());
                }
            }
            Some(checked)
        } else {
            None
        };
        let multiple = sites.len() > 1;
        let mut masks = vec![None; sites.len()];
        masks[0] = Some(0);
        for site in &mut sites {
            let incoming =
                masks[site.pc.number() - 1].ok_or("resume PC has no checked predecessor")?;
            let statements = &site
                .region
                .source(body)
                .ok_or("missing checked lexical region")?
                .stmts;
            if multiple {
                Self::inferred_await(&statements[site.range.start])?;
            }
            let mut written = 0;
            // A last step leaving an arm can use owned locals in this step,
            // but does not commit any of them into the enclosing region.
            if site.edge != ResumeEdge::Stop
                && site
                    .edge
                    .targets()
                    .all(|pc| site.region.contains(regions[pc.number() - 1]))
            {
                let local_names = names.entry(site.region).or_default();
                let allow_accumulator = site.region == ResumeRegion::ROOT
                    && counted_loop
                        .as_ref()
                        .is_some_and(|loop_| loop_.initializer == site.pc);
                for statement in &statements[site.range.clone()] {
                    if let (Some(unit), Stmt::Let { name, init, .. }) =
                        (units.get(site.pc.number() - 1), statement)
                    {
                        if init.id == unit.await_id {
                            // Its immediate match consumes this nominal value.
                            // Reserve the name but never put a delivery in a spill.
                            if !local_names.insert(name.as_str()) {
                                return Err("Unit delivery shadows a capture or local".into());
                            }
                            continue;
                        }
                    }
                    let Some(spill) = Self::spill(
                        project,
                        worker,
                        local_names,
                        statement,
                        site.region,
                        allow_accumulator,
                    )?
                    else {
                        continue;
                    };
                    if spill.mutable && spills.iter().any(|old| old.mutable) {
                        return Err("only one mutable scalar accumulator is allowed".into());
                    }
                    if spills.len() == RESUME_SPILLS {
                        return Err("resumable continuation exceeds twelve spill slots".into());
                    }
                    written |= 1 << spills.len();
                    spills.push(spill);
                }
            }
            if let Some(loop_) = &counted_loop {
                if loop_.initializer == site.pc {
                    written |= 1 << loop_.slot;
                }
            }
            site.incoming_mask = incoming;
            site.new_spill_mask = written;
            if matches!(site.edge, ResumeEdge::Repeat { .. }) {
                let checked = checked_loop.ok_or("missing checked resumable loop body")?;
                let loop_ = counted_loop.as_ref().ok_or("missing counted loop proof")?;
                site.writeback_mask = Self::accumulator_writes(site, checked, &spills, loop_.slot)?;
            }
            let initialized = incoming | written;
            let mut shared_outgoing = None;
            for next in site.edge.targets() {
                if next < site.pc {
                    return Err("continuation graph has an unproven backedge".into());
                }
                let target = regions
                    .get(next.number() - 1)
                    .ok_or("invalid checked resume index")?;
                let mut outgoing = initialized;
                for (i, spill) in spills.iter().enumerate() {
                    if initialized & (1 << i) != 0 && !spill.region.contains(*target) {
                        if !scalar(&spill.ty) {
                            return Err(
                                "cannot retire an owned lexical spill on a continuation edge"
                                    .into(),
                            );
                        }
                        outgoing &= !(1 << i);
                    }
                }
                if next == site.pc {
                    if !matches!(site.edge, ResumeEdge::Repeat { again, .. } if again == site.pc)
                        || outgoing != incoming
                        || written != 0
                    {
                        return Err("counted backedge must preserve exactly its entry state".into());
                    }
                    continue;
                }
                if shared_outgoing.is_some_and(|old| old != outgoing) {
                    return Err(
                        "conditional continuation edges must agree on surviving slots".into(),
                    );
                }
                shared_outgoing = Some(outgoing);
                let mask = &mut masks[next.number() - 1];
                if mask.is_some_and(|old| old != outgoing) {
                    return Err("incompatible spill masks at continuation convergence".into());
                }
                *mask = Some(outgoing);
            }
            site.outgoing_mask = shared_outgoing.unwrap_or(incoming);
        }
        let mut units = units.into_iter();
        Ok(Self {
            sites,
            slots: slot_types,
            spills,
            counted_loop,
            deadline_start: None,
            child_start: None,
            serial_child: None,
            unit_await: units.next(),
            unit_tail: units.collect(),
            unit_select: None,
            unit_graph: None,
            unit_nested: None,
            unit_range: None,
        })
    }

    pub(crate) fn for_unit_await(
        project: &CheckedProject,
        worker: &FnDef,
        pairs: Vec<(usize, super::UnitAwait)>,
    ) -> Result<Self, String> {
        let body = &worker.body.as_ref().ok_or("missing Unit body")?.stmts;
        let route = super::UnitAwait::route(worker, pairs.len())
            .ok_or("unsupported Unit capture or suspension layout")?;
        if !matches!(pairs.first(), Some((0, _))) {
            return Err("unsupported Unit capture or suspension layout".into());
        }
        let slots = worker.params.iter().map(|(_, ty)| Self::slot(ty))
            .collect::<Option<Vec<_>>>().ok_or("unsupported Unit capture")?;
        let mut sites: Vec<ResumeSite> = Vec::new();
        let mut units = Vec::new();
        for (ordinal, unit) in pairs {
            let wait = body.get(ordinal).and_then(Self::await_binding).ok_or("missing Unit wait")?;
            let ExprKind::Await(task) = &wait.kind else { return Err("missing Unit operand".into()); };
            let slot = Self::capture_index(project, worker, task)?;
            let index = sites.len();
            if route.get(index) != Some(&slot) || wait.id != unit.await_id || task.id != unit.operand {
                return Err("Unit waits must observe the certified Task slot for each PC".into());
            }
            let pc = Self::push_captured_site(&mut sites, wait, ResumeRegion::ROOT,
                ordinal..body.len(), slot, None)?;
            if index > 0 {
                let previous = &mut sites[index - 1];
                previous.range.end = ordinal;
                previous.edge = ResumeEdge::Jump(pc);
            }
            units.push(unit);
        }
        let plan = Self::finish_regions(project, worker, slots, sites, None, units)?;
        if !super::UnitAwait::valid_spill_profile(project, &plan) {
            return Err("a single-target Unit sequence requires its checked twelve-slot bool/int32 profile".into());
        }
        Ok(plan)
    }

    pub(crate) fn for_typed_child(
        child: super::ChildStart,
        slots: Vec<ResumeSlot>,
        wait: &Expr,
        next: Option<(super::ChildStart, &Expr, super::ChildEdge)>,
        end: usize,
    ) -> Result<Self, String> {
        let mut sites = Vec::new();
        let first = child.ordinal().checked_add(1).ok_or("invalid child ordinal")?;
        let boundary = next.as_ref().map_or(end, |(second, _, _)| second.ordinal());
        if first >= boundary || boundary > end || wait.id != child.await_id {
            return Err("missing checked child delivery".into());
        }
        Self::push_captured_site(&mut sites, wait, ResumeRegion::ROOT, first..boundary, 0, None)?;
        if child.live().len() > super::MAX_CHILD_SPILLS {
            return Err("too many scalar child spills".into());
        }
        // The first layout is dense. Stop preserves incoming metadata,
        // but does not request a writeback or any further dispatch.
        let spills = child.live().iter().map(|def| Spill {
            binding: def.binding.clone(),
            ty: def.ty.clone(),
            region: ResumeRegion::ROOT,
            mutable: false,
        }).collect();
        sites[0].incoming_mask = child.live_mask();
        sites[0].outgoing_mask = child.live_mask();
        let serial_child = if let Some((second, observe, edge)) = next {
            let start = boundary.checked_add(1).ok_or("invalid second ordinal")?;
            if start >= end || observe.id != second.await_id || observe.id == wait.id
                || second.live().len() > super::MAX_CHILD_SPILLS
                || edge.carry_mask & (edge.kill_mask | edge.birth_mask) != 0
                || child.live_mask() != (edge.carry_mask | edge.kill_mask)
                || second.live_mask() != (edge.carry_mask | edge.birth_mask)
            {
                return Err("invalid serial child transfer".into());
            }
            let pc = Self::push_captured_site(&mut sites, observe, ResumeRegion::ROOT, start..end, 0, None)?;
            sites[0].edge = ResumeEdge::Jump(pc);
            sites[0].outgoing_mask = second.live_mask();
            sites[0].new_spill_mask = edge.birth_mask;
            sites[1].incoming_mask = second.live_mask();
            sites[1].outgoing_mask = second.live_mask();
            Some(Box::new((edge, second)))
        } else {
            None
        };
        Ok(Self {
            sites,
            slots,
            spills,
            counted_loop: None,
            deadline_start: None,
            child_start: Some(child),
            serial_child,
            unit_await: None,
            unit_tail: Vec::new(),
            unit_select: None,
            unit_graph: None,
            unit_nested: None,
            unit_range: None,
        })
    }

    /// A produced Task is not a selected capture. Reuse the existing
    /// one-shot start/PC boundary, not the general captured Unit route.
    pub(crate) fn for_unit_deadline(
        project: &CheckedProject, worker: &FnDef, unit: super::UnitAwait,
    ) -> Result<Self, String> {
        let slots = worker.params.iter().map(|(_, t)| Self::slot(t))
            .collect::<Option<Vec<_>>>().ok_or("invalid local deadline captures")?;
        Self::local_deadline(project, worker, &slots, Some(unit))?
            .ok_or_else(|| "missing local deadline producer".into())
    }

    fn local_deadline(
        project: &CheckedProject, worker: &FnDef, slots: &[ResumeSlot], unit: Option<super::UnitAwait>,
    ) -> Result<Option<Self>, String> {
        let src = &worker.body.as_ref().ok_or("worker has no body")?.stmts;
        let produces_deadline = |init: &Expr| matches!(
            project.resolutions.get(init.id as usize), Some(Res::Builtin { name }) if name == "Task.AfterMs"
        );
        let Some((ordinal, Stmt::Let { name, mutable, init, .. })) = src.iter().enumerate().find(|(_, stmt)|
            matches!(stmt, Stmt::Let { init, .. } if produces_deadline(init)))
        else { return Ok(None); };
        if (worker.module == project.entry && worker.name == "main")
            || worker.annotations.iter().any(|a| matches!(a.name.as_str(), "test" | "Test"))
        {
            return Err("locally produced deadline requires a continuation-only worker, not main or a test entry".into());
        }
        if *mutable || worker.is_pub || slots.contains(&ResumeSlot::Task)
            || worker.params.iter().any(|(param, _)| param == name)
        {
            return Err("locally produced deadline requires an immutable, private, non-escaping Task binding".into());
        }
        let ExprKind::Call { args, .. } = &init.kind else { return Err("missing checked deadline producer".into()); };
        let [delay] = args.as_slice() else { return Err("missing checked deadline duration".into()); };
        if project.types.get(delay.id as usize) != Some(&Type::Int(crate::types::IntTy::I32))
            || !Self::deadline_operand(project, delay)
        {
            return Err("locally produced deadline requires a checked int32 scalar duration".into());
        }
        for stmt in &src[..ordinal] {
            let Stmt::Expr(expr) = stmt else {
                return Err("deadline start only allows straight-line literal print effects before its local Task".into());
            };
            let Some(call) = project.resolutions.get(expr.id as usize).and_then(|r| Call::lower(expr, r)) else {
                return Err("invalid checked deadline prologue".into());
            };
            if !matches!(call.target, CallTarget::Builtin("Io.Print" | "Io.Println"))
                || !matches!(call.arguments(), [text] if matches!(&text.kind,
                    ExprKind::Str(parts) if parts.iter().all(|part| matches!(part, StrSeg::Text(_)))))
            {
                return Err("deadline start only allows straight-line literal print effects before its local Task".into());
            }
        }
        let start = ordinal + 1;
        let wait = src.get(start).and_then(Self::await_binding)
            .ok_or("locally produced deadline must be joined by the immediately following binding")?;
        let task = if let Some(u) = &unit {
            let Some(Res::Compute { op }) = project.resolutions.get(wait.id as usize) else {
                return Err("missing checked local Unit await".into());
            };
            let Inputs::AwaitUnit(task) = op.bind(wait)? else {
                return Err("the local deadline must supply a typed Unit result".into());
            };
            if super::AsyncLocalDeadline::candidate(worker, project.entry) != Some(init.id)
                || ordinal != 1 || u.binding != *name || u.await_id != wait.id || u.operand != task.id
            {
                return Err("wrong local Unit producer or suspension".into());
            }
            task
        } else {
            Self::checked_task(project, ResumePc::FIRST, wait)?
        };
        if !matches!(&task.kind, ExprKind::Ident(binding) if binding == name)
            || !matches!(project.resolutions.get(task.id as usize), Some(Res::None))
        {
            return Err("the first await must join the local deadline exactly once".into());
        }
        let mut sites = Vec::new();
        Self::push_captured_site(&mut sites, wait, ResumeRegion::ROOT, start..src.len(), 0, None)?;
        Ok(Some(Self {
            sites,
            slots: slots.to_vec(),
            spills: Vec::new(),
            counted_loop: None,
            child_start: None,
            serial_child: None,
            unit_await: unit,
            unit_tail: Vec::new(),
            unit_select: None,
            unit_graph: None,
            unit_nested: None,
            unit_range: None,
            deadline_start: Some(DeadlineStart { producer: init.id, binding: name.clone(), ordinal, operand: delay.id }),
        }))
    }

    fn deadline_operand(project: &CheckedProject, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Int(_) | ExprKind::WideInt(_) => true,
            ExprKind::Ident(_) => matches!(project.resolutions.get(expr.id as usize), Some(Res::None)),
            ExprKind::Unary { op: UnOp::Neg, expr } => Self::deadline_operand(project, expr),
            ExprKind::Binary { op: BinOp::Add | BinOp::Sub | BinOp::Mul, left, right } =>
                Self::deadline_operand(project, left) && Self::deadline_operand(project, right),
            _ => false,
        }
    }

    fn await_binding(statement: &Stmt) -> Option<&Expr> {
        match statement {
            Stmt::Let { init, .. } if matches!(init.kind, ExprKind::Await(_)) => Some(init),
            _ => None,
        }
    }

    fn inferred_await(stmt: &Stmt) -> Result<(), String> {
        if matches!(
            stmt,
            Stmt::Let {
                mutable: false,
                ty: None,
                ..
            }
        ) {
            Ok(())
        } else {
            Err("sequential workers require inferred immutable await bindings".into())
        }
    }

    fn build_region(
        project: &CheckedProject,
        worker: &FnDef,
        sites: &mut Vec<ResumeSite>,
        body: &crate::ast::Block,
        region: ResumeRegion,
        counted: &mut Option<(ResumeLoop, Spill)>,
    ) -> Result<(ResumePc, ResumePc), String> {
        let root = region == ResumeRegion::ROOT;
        let first = body
            .stmts
            .first()
            .and_then(Self::await_binding)
            .ok_or(if root {
                "first binding must be a checked Task join await"
            } else {
                "each suspending arm must start with a checked Task join await"
            })?;
        let entry = Self::push_site(project, worker, sites, first, region, 0..1)?;
        let mut cursor = entry;
        let mut i = 1;
        while let Some(statement) = body.stmts.get(i) {
            if let Stmt::For {
                var,
                start,
                end,
                body: iteration,
                ..
            } = statement
            {
                if iteration
                    .stmts
                    .iter()
                    .any(|stmt| Self::await_binding(stmt).is_some())
                {
                    if !root || counted.is_some() {
                        return Err("only one checked top-level resumable range is allowed".into());
                    }
                    let (ExprKind::Int(0), ExprKind::Int(trips)) = (&start.kind, &end.kind) else {
                        return Err("resumable ranges require literal bounds 0..N".into());
                    };
                    if !(1..=MAX_RESUME_TRIPS).contains(trips) {
                        return Err("resumable ranges require one to eight iterations".into());
                    }
                    let ty = settle_literal(project.types[start.id as usize].clone());
                    if !matches!(ty, Type::Int(_))
                        || settle_literal(project.types[end.id as usize].clone()) != ty
                    {
                        return Err(
                            "resumable ranges require a checked signed induction type".into()
                        );
                    }
                    let first = iteration
                        .stmts
                        .first()
                        .and_then(Self::await_binding)
                        .ok_or("the first loop binding must be a checked Task join await")?;
                    let mut break_at = None;
                    for (ordinal, item) in iteration.stmts.iter().enumerate() {
                        let valid = match item {
                            Stmt::Expr(_) | Stmt::Assign { .. } => true,
                            Stmt::If {
                                then_block,
                                else_block: None,
                                ..
                            } if matches!(then_block.stmts.as_slice(), [Stmt::Break(_)]) => {
                                if break_at.replace(ordinal).is_some() {
                                    return Err("at most one guarded break is allowed in the resumable range".into());
                                }
                                true
                            }
                            Stmt::Let {
                                name,
                                mutable: false,
                                ty: None,
                                ..
                            } => {
                                name != var && (ordinal == 0 || Self::await_binding(item).is_none())
                            }
                            _ => false,
                        };
                        if !valid {
                            return Err("a resumable iteration requires one leading await and straight-line immutable statements without induction shadowing".into());
                        }
                    }
                    let exit = body.stmts.get(i + 1).and_then(Self::await_binding)
                        .ok_or("a resumable range must converge at the immediately following top-level await")?;
                    let lexical = ResumeRegion::range(i);
                    let first_pc = ResumePc::from_index(sites.len())
                        .ok_or("at most eight checked Task awaits are allowed")?;
                    let task = Self::checked_task(project, first_pc, first)?;
                    let (primary, alternate) =
                        Self::loop_selection(project, worker, task, var, &ty, *trips)?;
                    let again = Self::push_captured_site(
                        sites,
                        first,
                        lexical,
                        0..iteration.stmts.len(),
                        primary,
                        alternate,
                    )?;
                    let exit = Self::push_site(project, worker, sites, exit, region, i + 1..i + 2)?;
                    let source = &mut sites[cursor.number() - 1];
                    source.range.end = i;
                    source.edge = ResumeEdge::Jump(again);
                    sites[again.number() - 1].edge = ResumeEdge::Repeat { again, exit };
                    *counted = Some((
                        ResumeLoop {
                            initializer: cursor,
                            slot: 0,
                            trips: *trips,
                            break_at,
                        },
                        Spill {
                            binding: var.clone(),
                            ty,
                            region: lexical,
                            mutable: false,
                        },
                    ));
                    cursor = exit;
                    i += 2;
                    continue;
                }
            }

            if let Stmt::If {
                then_block,
                else_block,
                ..
            } = statement
            {
                let has_await = |arm: &crate::ast::Block| {
                    arm.stmts
                        .iter()
                        .any(|stmt| Self::await_binding(stmt).is_some())
                };
                if has_await(then_block) || else_block.as_ref().is_some_and(has_await) {
                    let else_block = else_block.as_ref().ok_or(
                        "await is outside the supported continuation: a suspending if requires an explicit else arm",
                    )?;
                    let join = body.stmts.get(i + 1).and_then(Self::await_binding).ok_or(if root {
                        "suspending if/else must converge at the immediately following top-level await"
                    } else {
                        "nested suspending if/else must converge at the immediately following await in its lexical arm"
                    })?;
                    let (on_true, true_exit) = Self::build_region(
                        project,
                        worker,
                        sites,
                        then_block,
                        region.arm(i, true)?,
                        counted,
                    )?;
                    let (on_false, false_exit) = Self::build_region(
                        project,
                        worker,
                        sites,
                        else_block,
                        region.arm(i, false)?,
                        counted,
                    )?;
                    let merge =
                        Self::push_site(project, worker, sites, join, region, i + 1..i + 2)?;
                    let source = &mut sites[cursor.number() - 1];
                    source.range.end = i;
                    source.edge = ResumeEdge::Select {
                        branch: i,
                        on_true,
                        on_false,
                    };
                    for arm in [true_exit, false_exit] {
                        sites[arm.number() - 1].edge = ResumeEdge::Jump(merge);
                    }
                    cursor = merge;
                    i += 2;
                    continue;
                }
            }
            if let Some(init) = Self::await_binding(statement) {
                if !root {
                    return Err("after the arm await only straight-line immutable bindings and checked expressions are allowed outside a nested convergence".into());
                }
                let next = Self::push_site(project, worker, sites, init, region, i..i + 1)?;
                let source = &mut sites[cursor.number() - 1];
                source.range.end = i;
                source.edge = ResumeEdge::Jump(next);
                cursor = next;
            } else if !root
                && !matches!(
                    statement,
                    Stmt::Expr(_)
                        | Stmt::Let {
                            mutable: false,
                            ty: None,
                            ..
                        }
                )
            {
                return Err("after the arm await only straight-line immutable bindings and checked expressions are allowed outside a nested convergence".into());
            }
            i += 1;
        }
        sites[cursor.number() - 1].range.end = body.stmts.len();
        Ok((entry, cursor))
    }

    fn push_site(
        project: &CheckedProject,
        worker: &FnDef,
        sites: &mut Vec<ResumeSite>,
        init: &Expr,
        region: ResumeRegion,
        range: Range<usize>,
    ) -> Result<ResumePc, String> {
        let pc = ResumePc::from_index(sites.len())
            .ok_or("at most eight checked Task awaits are allowed")?;
        let task = Self::checked_task(project, pc, init)?;
        let slot = Self::capture_index(project, worker, task)?;
        Self::push_captured_site(sites, init, region, range, slot, None)
    }

    fn push_captured_site(
        sites: &mut Vec<ResumeSite>,
        init: &Expr,
        region: ResumeRegion,
        range: Range<usize>,
        task_slot: usize,
        alternate_task: Option<AlternateTask>,
    ) -> Result<ResumePc, String> {
        let pc = ResumePc::from_index(sites.len())
            .ok_or("at most eight checked Task awaits are allowed")?;
        sites.push(ResumeSite {
            pc,
            await_id: init.id,
            task_slot,
            alternate_task,
            region,
            range,
            edge: ResumeEdge::Stop,
            incoming_mask: 0,
            new_spill_mask: 0,
            writeback_mask: 0,
            outgoing_mask: 0,
        });
        Ok(pc)
    }

    pub(super) fn clones_capture(
        project: &CheckedProject, worker: &FnDef, init: &Expr, ty: &Type,
    ) -> bool {
        let Some(res) = project.resolutions.get(init.id as usize) else { return false; };
        Call::lower(init, res).is_some_and(|call| {
            matches!(call.target, CallTarget::BuiltinMethod { name: "Clone", receiver }
                if matches!(&receiver.kind, ExprKind::Ident(receiver)
                    if worker.params.iter().any(|(param, param_ty)| param == receiver && param_ty == ty)))
        })
    }

    fn spill<'a>(
        project: &CheckedProject,
        worker: &FnDef,
        names: &mut BTreeSet<&'a str>,
        statement: &'a Stmt,
        region: ResumeRegion,
        allow_accumulator: bool,
    ) -> Result<Option<Spill>, String> {
        let (name, init, mutable) = match statement {
            Stmt::Expr(_) => return Ok(None), // closed effects are checked in scoped_failure
            Stmt::Let { name, mutable, ty: None, init, .. } if !mutable || allow_accumulator => (name, init, *mutable),
            Stmt::Return { .. } => return Err("an await after an unconditional return is not a continuation site".into()),
            _ => return Err("between awaits only straight-line immutable bindings and checked expressions are allowed".into()),
        };
        if !names.insert(name.as_str()) {
            return Err("await or middle binding shadows a capture or local".into());
        }
        let ty = settle_literal(project.types[init.id as usize].clone());
        if mutable && !scalar(&ty) {
            return Err("a resumable accumulator must be a checked scalar".into());
        }
        if region != ResumeRegion::ROOT && !scalar(&ty) {
            return Err("only scalars may cross a suspension from a lexical arm".into());
        }
        match Self::slot(&ty) {
            Some(ResumeSlot::Scalar) => {}
            Some(ResumeSlot::RetainedArc) => {
                if !Self::clones_capture(project, worker, init, &ty) {
                    return Err("an Arc spill must clone a retained Arc capture".into());
                }
            }
            _ => return Err("between awaits a spill must be a scalar or integer Arc".into()),
        }
        Ok(Some(Spill {
            binding: name.clone(),
            ty,
            region,
            mutable,
        }))
    }

    /// Scope identity here is the root region plus a checked local name. An
    /// induction or iteration binding must never intercept that local.
    fn accumulator_writes(
        site: &ResumeSite,
        checked: &Body,
        spills: &[Spill],
        induction: usize,
    ) -> Result<i64, String> {
        let instructions = site
            .instructions(checked)
            .ok_or("missing checked iteration instructions")?;
        let mut written = 0;
        for instruction in instructions {
            let Statement::Assign(store) = &instruction.op else {
                continue;
            };
            let Place::Local(name) = store.destination() else {
                return Err(
                    "resumable iteration stores must target the outer scalar accumulator local"
                        .into(),
                );
            };
            let (slot, spill) = spills
                .iter()
                .enumerate()
                .find(|(slot, spill)| {
                    spill.mutable
                        && spill.region == ResumeRegion::ROOT
                        && spill.binding == name
                        && site.incoming_mask & (1 << slot) != 0
                })
                .ok_or(
                    "resumable iteration stores must target the outer scalar accumulator local",
                )?;
            if spill.ty != store.ty || !scalar(&store.ty) {
                return Err("a resumed store must preserve its checked accumulator type".into());
            }
            if spills[induction].binding == name || instructions.iter().any(|item| {
                matches!(&item.op, Statement::Bind { name: binding, .. } if binding == name)
            }) {
                return Err("the iteration cannot shadow its mutable outer accumulator".into());
            }
            written |= 1 << slot;
        }
        Ok(written)
    }

    fn checked_task<'a>(
        project: &CheckedProject,
        pc: ResumePc,
        init: &'a Expr,
    ) -> Result<&'a Expr, String> {
        let error = if pc == ResumePc::FIRST {
            "first binding must be a checked Task join await"
        } else {
            "sequential binding must be a checked Task join await"
        };
        if project.types[init.id as usize] != Type::Bool {
            return Err(error.into());
        }
        let Res::Compute { op } = project.resolutions[init.id as usize] else {
            return Err(error.into());
        };
        let Inputs::AwaitTaskJoin(join) = op.bind(init)? else {
            return Err(error.into());
        };
        Ok(join.task)
    }

    fn capture_index(
        project: &CheckedProject,
        worker: &FnDef,
        task: &Expr,
    ) -> Result<usize, String> {
        let error = "awaited Task must be a captured parameter";
        let ExprKind::Ident(name) = &task.kind else {
            return Err(error.into());
        };
        if !matches!(project.resolutions[task.id as usize], Res::None) {
            return Err(error.into());
        }
        worker
            .params
            .iter()
            .position(|(param, ty)| param == name && *ty == Type::Task)
            .ok_or_else(|| error.into())
    }

    fn loop_selection(
        project: &CheckedProject,
        worker: &FnDef,
        task: &Expr,
        induction: &str,
        ty: &Type,
        trips: i64,
    ) -> Result<(usize, Option<AlternateTask>), String> {
        let Some(choices) = MatchPlan::lower(task) else {
            return Self::capture_index(project, worker, task).map(|slot| (slot, None));
        };
        if trips < 2 {
            return Err("scheduled Task selection requires at least two iterations".into());
        }
        let mut slots = [None; 2];
        for arm in choices.arms() {
            let PatternPlan::Constant(test) = arm.pattern else {
                return Err("scheduled Task selection requires exactly true and false arms".into());
            };
            let ExprKind::Bool(value) = test.kind else {
                return Err("scheduled Task selection requires two boolean arms".into());
            };
            if arm.guard.is_some() || slots[usize::from(value)].is_some() {
                return Err(
                    "scheduled Task selection does not allow guards or duplicate arms".into(),
                );
            }
            slots[usize::from(value)] = Some(Self::capture_index(project, worker, arm.result)?);
        }
        let [Some(alternate), Some(primary)] = slots else {
            return Err("scheduled Task selection needs both boolean arms".into());
        };
        if primary == alternate {
            return Err("scheduled waits require two distinct captured Task parameters".into());
        }

        // No user expression runs in the scheduler. Enumerate the bounded
        // induction domain using only checked pure nontrapping computations.
        let width = Integer::of(ty).ok_or("missing checked induction width")?;
        let mut iterations = 0u8;
        for i in 0..trips {
            let mut fuel = 64;
            let Some(SelectorValue::Bool(primary)) =
                prove_selector(project, choices.subject, induction, width, i, &mut fuel, 0)
            else {
                return Err("scheduled Task selection requires a pure checked induction predicate (signed comparisons, boolean operators, and remainder by a positive literal)".into());
            };
            iterations |= u8::from(!primary) << i;
        }
        if iterations == 0 || u16::from(iterations) == (1u16 << trips) - 1 {
            return Err(
                "scheduled Task selection must choose both captures across the checked range"
                    .into(),
            );
        }
        Ok((
            primary,
            Some(AlternateTask {
                slot: alternate,
                iterations,
            }),
        ))
    }

    pub(crate) fn slot(ty: &Type) -> Option<ResumeSlot> {
        Some(match ty {
            ty if scalar(ty) => ResumeSlot::Scalar,
            Type::Task => ResumeSlot::Task,
            Type::Channel(payload) if integer(payload) => ResumeSlot::Channel,
            Type::Arc(payload) if integer(payload) => ResumeSlot::RetainedArc,
            _ => return None,
        })
    }

    /// No capture expression can call, transfer, allocate or trap. Retain
    /// only after all raw captures have already been evaluated.
    pub(crate) fn pure_capture(expr: &Expr, res: &Res) -> bool {
        matches!(
            (&expr.kind, res),
            (ExprKind::Ident(_), Res::None)
                | (
                    ExprKind::Int(_)
                        | ExprKind::WideInt(_)
                        | ExprKind::Float(_)
                        | ExprKind::Bool(_),
                    _
                )
        )
    }
}

#[derive(Clone, Copy)]
enum SelectorValue {
    Bool(bool),
    Signed(i64),
}

/// Authenticate both sides of short-circuit operations, even if the runtime
/// would skip one. A passive scheduler never evaluates an effect, a trap,
/// a capture, or a value that changes between iterations.
fn prove_selector(
    project: &CheckedProject,
    expr: &Expr,
    induction: &str,
    width: Integer,
    iteration: i64,
    fuel: &mut usize,
    depth: usize,
) -> Option<SelectorValue> {
    *fuel = fuel.checked_sub(1)?;
    if depth > 16 {
        return None;
    }
    let ty = settle_literal(project.types.get(expr.id as usize)?.clone());
    let res = project.resolutions.get(expr.id as usize)?;
    let mut next = |operand| {
        prove_selector(
            project,
            operand,
            induction,
            width,
            iteration,
            fuel,
            depth + 1,
        )
    };
    let value = match (&expr.kind, res) {
        (ExprKind::Bool(value), Res::None) => SelectorValue::Bool(*value),
        (ExprKind::Ident(name), Res::None) if name == induction => SelectorValue::Signed(iteration),
        (ExprKind::Int(bits), Res::None) if width.wrap(*bits) == *bits => {
            SelectorValue::Signed(*bits)
        }
        (_, Res::Compute { op }) => match op.bind(expr).ok()? {
            Inputs::Unary(UnOp::Not, inner) => {
                let SelectorValue::Bool(value) = next(inner)? else {
                    return None;
                };
                SelectorValue::Bool(!value)
            }
            Inputs::StopOn(stop, left, right) => {
                let SelectorValue::Bool(a) = next(left)? else {
                    return None;
                };
                let SelectorValue::Bool(b) = next(right)? else {
                    return None;
                };
                SelectorValue::Bool(if a == stop { a } else { b })
            }
            Inputs::Binary(BinOp::Mod, left, right)
                if op.integer == Some(width)
                    && matches!(width, Integer::Signed(_))
                    && matches!(right.kind, ExprKind::Int(divisor) if divisor > 0) =>
            {
                let SelectorValue::Signed(a) = next(left)? else {
                    return None;
                };
                let SelectorValue::Signed(b) = next(right)? else {
                    return None;
                };
                SelectorValue::Signed(width.arithmetic(BinOp::Mod, a, b).ok()?)
            }
            Inputs::Binary(
                cmp @ (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge),
                left,
                right,
            ) => {
                let SelectorValue::Signed(a) = next(left)? else {
                    return None;
                };
                let SelectorValue::Signed(b) = next(right)? else {
                    return None;
                };
                let result = match cmp {
                    BinOp::Eq => a == b,
                    BinOp::Ne => a != b,
                    BinOp::Lt => a < b,
                    BinOp::Le => a <= b,
                    BinOp::Gt => a > b,
                    BinOp::Ge => a >= b,
                    _ => return None,
                };
                SelectorValue::Bool(result)
            }
            _ => return None,
        },
        _ => return None,
    };
    match value {
        SelectorValue::Bool(_) if ty == Type::Bool => Some(value),
        SelectorValue::Signed(_) if Integer::of(&ty) == Some(width) => Some(value),
        _ => None,
    }
}

// Mutate the project's own registered plan: passing an unrelated clone to
// matches() would exercise only project equality, not the graph verifier.
#[cfg(test)]
#[test]
fn unit_pair_rejects_corrupt_graph() {
    const INPUT: &str = include_str!("../../tests/support/typed_unit_two_joins.wang.txt");
    if !super::TYPED_ASYNC_ENABLED {
        return;
    }
    let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), INPUT.into())]).unwrap();
    let key = format!("m{}::work", p.entry);
    let valid = |program: &CheckedProject| {
        let plan = program.continuation(&key).unwrap();
        plan.unit_await.as_ref().unwrap().matches(program, &program.functions[&key], plan)
    };
    assert!(valid(&p));
    let faults: &[fn(&mut ContinuationPlan)] = &[
        |p| p.unit_tail.clear(),
        |p| p.unit_tail[0] = p.unit_await.as_ref().unwrap().clone(),
        |p| p.unit_tail[0].operand = p.unit_await.as_ref().unwrap().operand,
        |p| p.unit_tail[0].subject_id = p.unit_await.as_ref().unwrap().subject_id,
        |p| p.unit_tail[0].match_id = p.unit_await.as_ref().unwrap().match_id,
        |p| p.unit_tail[0].binding = "first".into(),
        |p| p.sites[1].pc = ResumePc::FIRST,
        |p| p.sites[1].task_slot = 0,
        |p| p.sites[0].edge = ResumeEdge::Stop,
        |p| p.sites[1].edge = ResumeEdge::Jump(ResumePc::FIRST),
        |p| p.sites[0].range.end -= 1,
        |p| p.sites[0].new_spill_mask = 3,
        |p| p.sites[1].incoming_mask = 3,
        |p| p.sites[1].outgoing_mask = 0,
        |p| p.sites[1].writeback_mask = 1,
        |p| p.slots[1] = ResumeSlot::Scalar,
        |p| p.spills.swap(1, 2),
        |p| p.spills[1].ty = Type::Bool,
        |p| p.spills[1].mutable = true,
    ];
    for (index, fault) in faults.iter().enumerate() {
        let mut changed = (*p).clone();
        fault(changed.resumable_tasks.get_mut(&key).unwrap());
        assert!(!valid(&changed), "accepted stale graph mutation {index}");
    }
}

#[cfg(test)]
#[test]
fn unit_triple_rejects_corrupt_graph() {
    const INPUT: &str = include_str!("../../tests/support/typed_unit_chain.wang.txt");
    if !super::TYPED_ASYNC_ENABLED {
        return;
    }
    let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), INPUT.into())]).unwrap();
    let key = format!("m{}::spill_failure", p.entry);
    let valid = |program: &CheckedProject| {
        let plan = program.continuation(&key).unwrap();
        plan.unit_await.as_ref().unwrap().matches(program, &program.functions[&key], plan)
    };
    assert!(valid(&p));
    let faults: &[fn(&mut ContinuationPlan)] = &[
        |p| { p.unit_tail.pop(); },
        |p| p.unit_tail[1] = p.unit_await.as_ref().unwrap().clone(),
        |p| p.unit_tail[1].operand = p.unit_tail[0].operand,
        |p| p.unit_tail[1].match_id = p.unit_tail[0].match_id,
        |p| p.unit_tail[1].subject_id = p.unit_tail[0].subject_id,
        |p| p.unit_tail[1].binding = "next".into(),
        |p| p.sites[2].pc = ResumePc(0),
        |p| p.sites[2].pc = p.sites[1].pc,
        |p| p.sites[2].task_slot = 1,
        |p| p.sites[1].edge = ResumeEdge::Stop,
        |p| p.sites[2].edge = ResumeEdge::Jump(ResumePc::FIRST),
        |p| p.sites[2].range.start -= 1,
        |p| p.sites[1].incoming_mask = 0,
        |p| p.sites[1].new_spill_mask = 31,
        |p| p.sites[1].outgoing_mask = 3,
        |p| p.sites[2].incoming_mask = 3,
        |p| p.sites[2].writeback_mask = 2,
        |p| p.slots[2] = ResumeSlot::Task,
        |p| p.spills.swap(1, 3),
        |p| p.spills[3].ty = Type::Bool,
        |p| p.spills[3].mutable = true,
    ];
    for (index, fault) in faults.iter().enumerate() {
        let mut changed = (*p).clone();
        fault(changed.resumable_tasks.get_mut(&key).unwrap());
        assert!(!valid(&changed), "accepted stale third-site mutation {index}");
    }
}

#[cfg(test)]
#[test]
fn unit_capacity_rejects_corrupt_graph() {
    const INPUT: &str = include_str!("../../tests/support/typed_unit_sequence_limit.wang.txt");
    if !super::TYPED_ASYNC_ENABLED {
        return;
    }
    let p = crate::driver::build_sources("main.wang", &[("main.wang".into(), INPUT.into())]).unwrap();
    let key = format!("m{}::maximum", p.entry);
    let valid = |program: &CheckedProject| {
        let plan = program.continuation(&key).unwrap();
        plan.unit_await.as_ref().unwrap().matches(program, &program.functions[&key], plan)
    };
    assert!(valid(&p));
    let plan = p.continuation(&key).unwrap();
    let all_ids: BTreeSet<_> = plan.unit_sites()
        .flat_map(|u| [u.await_id, u.operand, u.match_id, u.subject_id]).collect();
    assert_eq!(all_ids.len(), 32);
    let faults: &[fn(&mut ContinuationPlan)] = &[
        |p| { p.unit_tail.pop(); },
        |p| p.unit_tail[6] = p.unit_tail[5].clone(),
        |p| p.unit_tail[6].subject_id = p.unit_await.as_ref().unwrap().subject_id,
        |p| p.unit_tail[6].operand = p.unit_tail[5].operand,
        |p| p.unit_tail[6].match_id = p.unit_tail[2].match_id,
        |p| p.sites[7].pc = ResumePc(9),
        |p| p.sites[7].task_slot = 1,
        |p| p.sites[7].edge = ResumeEdge::Jump(ResumePc::FIRST),
        |p| p.sites[6].edge = ResumeEdge::Stop,
        |p| p.sites[6].new_spill_mask = 0,
        |p| p.sites[7].incoming_mask = 2047,
        |p| p.sites[7].writeback_mask = 2048,
        |p| p.spills[11].ty = Type::Int(crate::types::IntTy::I32),
        |p| p.spills[11].mutable = true,
        |p| p.spills.swap(10, 11),
        |p| p.spills.push(p.spills[11].clone()),
    ];
    for (index, fault) in faults.iter().enumerate() {
        let mut changed = (*p).clone();
        fault(changed.resumable_tasks.get_mut(&key).unwrap());
        assert!(!valid(&changed), "accepted stale capacity mutation {index}");
    }
}
