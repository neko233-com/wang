//! Checked shape of the bounded Task-join machine. Not a persisted frame ABI.
use std::{collections::BTreeSet, ops::Range};

use crate::{
    ast::{Expr, ExprId, ExprKind, Stmt},
    checker::{settle_literal, CheckedProject, FnDef, Res},
    types::Type,
};

use super::{Body, Call, CallTarget, Inputs, Instruction, Statement};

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

/// A one-based machine position. Zero is reserved for terminal/no next PC.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeRegion {
    Outer,
    Arm { branch: usize, truth: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeEdge {
    Stop,
    Jump(ResumePc),
    Select {
        branch: usize,
        on_true: ResumePc,
        on_false: ResumePc,
    },
}

impl ResumeEdge {
    pub fn permits(self, next: ResumePc) -> bool {
        match self {
            Self::Stop => false,
            Self::Jump(pc) => pc == next,
            Self::Select {
                on_true, on_false, ..
            } => next == on_true || next == on_false,
        }
    }

    /// The branch expression is looked up by the same checked instruction
    /// coordinate used to enter the lexical arm, not re-lowered by a backend.
    pub fn condition(body: &Body, branch: usize) -> Option<&Expr> {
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
pub struct ResumeSite {
    pub pc: ResumePc,
    pub await_id: ExprId,
    pub task_slot: usize,
    pub edge: ResumeEdge,
    pub incoming_mask: i64,
    pub new_spill_mask: i64,
    pub region: ResumeRegion,
    range: Range<usize>,
}

impl ResumeSite {
    pub fn instructions<'a>(&self, outer: &'a Body) -> Option<&'a [Instruction]> {
        let body = match self.region {
            ResumeRegion::Outer => outer,
            ResumeRegion::Arm { branch, truth } => {
                let Statement::Branch {
                    if_true,
                    if_false: Some(if_false),
                    ..
                } = &outer.instructions.get(branch)?.op
                else {
                    return None;
                };
                if truth {
                    if_true
                } else {
                    if_false
                }
            }
        };
        body.instructions.get(self.range.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spill {
    pub binding: String,
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContinuationPlan {
    pub sites: Vec<ResumeSite>,
    pub slots: Vec<ResumeSlot>,
    pub spills: Vec<Spill>,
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

    /// Immutable 8×8 adjacency mask. The scheduler must never register a
    /// PC not permitted by the generated step's checked outgoing edges.
    pub fn packed_edges(&self) -> i64 {
        let mut edges = 0;
        for site in &self.sites {
            for target in &self.sites {
                if site.edge.permits(target.pc) {
                    edges |= 1i64
                        << ((site.pc.number() - 1) * MAX_RESUME_SITES + target.pc.number() - 1);
                }
            }
        }
        edges
    }

    /// Two bits per site select a captured target. The high four bits
    /// authenticate all typed Task captures, including those forwarded to a
    /// scoped child instead of awaited by this frame.
    pub fn packed_targets(&self) -> i64 {
        let mask = self.slots.iter().enumerate().fold(0, |bits, (slot, kind)| {
            bits | (i64::from(*kind == ResumeSlot::Task) << slot)
        });
        self.sites
            .iter()
            .fold(mask << (2 * MAX_RESUME_SITES), |bits, site| {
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
        let mut sites = Vec::new();
        let mut branch = None;
        for (i, statement) in body.stmts.iter().enumerate() {
            if let Some(init) = Self::await_binding(statement) {
                Self::push_site(
                    project,
                    worker,
                    &mut sites,
                    init,
                    ResumeRegion::Outer,
                    i..i + 1,
                )?;
            }
            let Stmt::If {
                then_block,
                else_block,
                ..
            } = statement
            else {
                continue;
            };
            let has_await = |arm: &crate::ast::Block| {
                arm.stmts.iter().any(|s| Self::await_binding(s).is_some())
            };
            if !has_await(then_block) && !else_block.as_ref().is_some_and(has_await) {
                continue;
            }
            if sites.is_empty() || branch.is_some() {
                return Err(
                    "only one checked suspending if/else is allowed after the first await".into(),
                );
            }
            let Some(else_block) = else_block else {
                return Err("await is outside the supported continuation: a suspending if requires an explicit else arm".into());
            };
            if body
                .stmts
                .get(i + 1)
                .and_then(Self::await_binding)
                .is_none()
            {
                return Err(
                    "suspending if/else must converge at the immediately following top-level await"
                        .into(),
                );
            }
            let source = sites.len() - 1;
            for (truth, arm) in [(true, then_block), (false, else_block)] {
                let init = arm
                    .stmts
                    .first()
                    .and_then(Self::await_binding)
                    .ok_or("each suspending arm must start with a checked Task join await")?;
                Self::inferred_await(&arm.stmts[0])?;
                for statement in &arm.stmts[1..] {
                    if Self::await_binding(statement).is_some()
                        || !matches!(
                            statement,
                            Stmt::Expr(_)
                                | Stmt::Let {
                                    mutable: false,
                                    ty: None,
                                    ..
                                }
                        )
                    {
                        return Err("after the arm await only straight-line immutable bindings and checked expressions are allowed".into());
                    }
                }
                Self::push_site(
                    project,
                    worker,
                    &mut sites,
                    init,
                    ResumeRegion::Arm { branch: i, truth },
                    0..arm.stmts.len(),
                )?;
            }
            branch = Some((i, source));
        }
        if !matches!(sites.first(), Some(site) if site.region == ResumeRegion::Outer && site.range.start == 0)
        {
            return Err("first binding must be a checked Task join await".into());
        }
        let mut spills = Vec::new();
        let mut names = worker
            .params
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<BTreeSet<_>>();
        let mut masks = vec![None; sites.len()];
        masks[0] = Some(0);
        for index in 0..sites.len() {
            let next = |index: usize| sites.get(index).map(|site| site.pc);
            let incoming_mask = masks[index].ok_or("resume PC has no checked predecessor")?;
            let site = &sites[index];
            let (end, edge) = match (site.region, branch) {
                (ResumeRegion::Outer, Some((instruction, source))) if index == source => (
                    instruction,
                    ResumeEdge::Select {
                        branch: instruction,
                        on_true: next(index + 1).ok_or("missing true continuation")?,
                        on_false: next(index + 2).ok_or("missing false continuation")?,
                    },
                ),
                (ResumeRegion::Arm { truth, .. }, _) => (
                    site.range.end,
                    ResumeEdge::Jump(
                        next(index + if truth { 2 } else { 1 })
                            .ok_or("missing convergence continuation")?,
                    ),
                ),
                (ResumeRegion::Outer, _) => match sites.get(index + 1) {
                    Some(next) => (next.range.start, ResumeEdge::Jump(next.pc)),
                    None => (body.stmts.len(), ResumeEdge::Stop),
                },
            };

            let mut new_spill_mask = 0;
            if site.region == ResumeRegion::Outer {
                if sites.len() > 1 {
                    Self::inferred_await(&body.stmts[site.range.start])?;
                }
                if edge != ResumeEdge::Stop {
                    for statement in &body.stmts[site.range.start..end] {
                        let Some(spill) = Self::spill(project, worker, &mut names, statement)?
                        else {
                            continue;
                        };
                        if spills.len() == RESUME_SPILLS {
                            return Err("resumable continuation exceeds twelve spill slots".into());
                        }
                        new_spill_mask |= 1 << spills.len();
                        spills.push(spill);
                    }
                }
            }
            let site = &mut sites[index];
            site.range.end = end;
            site.edge = edge;
            site.incoming_mask = incoming_mask;
            site.new_spill_mask = new_spill_mask;
            // Every incoming edge to a convergence point must agree on
            // initialization. Lexical arm locals are dropped, never merged.
            let outgoing = incoming_mask | new_spill_mask;
            for (index, mask) in masks.iter_mut().enumerate().skip(index + 1) {
                let target = ResumePc::from_index(index).ok_or("invalid checked resume index")?;
                if edge.permits(target) {
                    if mask.is_some_and(|old| old != outgoing) {
                        return Err("incompatible spill masks at continuation convergence".into());
                    }
                    *mask = Some(outgoing);
                }
            }
        }
        Ok(Self {
            sites,
            slots: slot_types,
            spills,
        })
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

    fn push_site(
        project: &CheckedProject,
        worker: &FnDef,
        sites: &mut Vec<ResumeSite>,
        init: &Expr,
        region: ResumeRegion,
        range: Range<usize>,
    ) -> Result<(), String> {
        let pc = ResumePc::from_index(sites.len())
            .ok_or("at most eight checked Task awaits are allowed")?;
        let task_slot = Self::check_site(project, worker, pc, init)?;
        sites.push(ResumeSite {
            pc,
            await_id: init.id,
            task_slot,
            region,
            range,
            edge: ResumeEdge::Stop,
            incoming_mask: 0,
            new_spill_mask: 0,
        });
        Ok(())
    }

    fn spill<'a>(
        project: &CheckedProject,
        worker: &FnDef,
        names: &mut BTreeSet<&'a str>,
        statement: &'a Stmt,
    ) -> Result<Option<Spill>, String> {
        let (name, init) = match statement {
            Stmt::Expr(_) => return Ok(None), // closed effects are checked in scoped_failure
            Stmt::Let { name, mutable: false, ty: None, init, .. } => (name, init),
            Stmt::Return { .. } => return Err("an await after an unconditional return is not a continuation site".into()),
            _ => return Err("between awaits only straight-line immutable bindings and checked expressions are allowed".into()),
        };
        if !names.insert(name.as_str()) {
            return Err("await or middle binding shadows a capture or local".into());
        }
        let ty = settle_literal(project.types[init.id as usize].clone());
        match Self::slot(&ty) {
            Some(ResumeSlot::Scalar) => {}
            Some(ResumeSlot::RetainedArc) => {
                let call = Call::lower(init, &project.resolutions[init.id as usize]);
                let cloned_capture = call.is_some_and(|call| {
                    matches!(call.target, CallTarget::BuiltinMethod { name: "Clone", receiver }
                        if matches!(&receiver.kind, ExprKind::Ident(receiver)
                            if worker.params.iter().any(|(param, param_ty)| param == receiver && *param_ty == ty)))
                });
                if !cloned_capture {
                    return Err("an Arc spill must clone a retained Arc capture".into());
                }
            }
            _ => return Err("between awaits a spill must be a scalar or integer Arc".into()),
        }
        Ok(Some(Spill {
            binding: name.clone(),
            ty,
        }))
    }

    fn check_site(
        project: &CheckedProject,
        worker: &FnDef,
        pc: ResumePc,
        init: &Expr,
    ) -> Result<usize, String> {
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
        let ExprKind::Ident(name) = &join.task.kind else {
            return Err("awaited Task must be a captured parameter".into());
        };
        let task_slot = worker
            .params
            .iter()
            .position(|(param, ty)| param == name && *ty == Type::Task)
            .ok_or("awaited Task must be a captured parameter")?;
        Ok(task_slot)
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
                | (ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_), _)
        )
    }
}
