//! Checked shape of the bounded Task-join machine. Not a persisted frame ABI.
use crate::{
    ast::{Expr, ExprId, ExprKind, Stmt},
    checker::{settle_literal, CheckedProject, FnDef, Res},
    types::Type,
};

use super::{Call, CallTarget, Inputs};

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
    pub fn next(self) -> Option<Self> {
        Self::from_index(self.number())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumeSite {
    pub pc: ResumePc,
    pub await_id: ExprId,
    pub instruction: usize,
    pub task_slot: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spill {
    pub binding: String,
    pub ty: Type,
    /// A stage initializes its own slots before handing over its frame.
    pub initialized_by: ResumePc,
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

    pub fn successor(&self, pc: ResumePc) -> Option<&ResumeSite> {
        self.site(pc.next()?)
    }

    /// Prior stage slots form an initialized prefix because local declarations
    /// are sequential. This precise mask is verified before a native resume.
    pub fn initialized_mask(&self, pc: ResumePc) -> i64 {
        let count = self
            .spills
            .iter()
            .take_while(|spill| spill.initialized_by < pc)
            .count();
        (1 << count) - 1
    }

    /// Two bits per site select an already validated launch capture.
    pub fn packed_targets(&self) -> i64 {
        self.sites.iter().fold(0, |bits, site| {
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
        for (i, statement) in body.stmts.iter().enumerate() {
            let Stmt::Let { init, .. } = statement else {
                continue;
            };
            if !matches!(init.kind, ExprKind::Await(_)) {
                continue;
            }
            let pc = ResumePc::from_index(sites.len())
                .ok_or("at most eight checked Task awaits are allowed")?;
            sites.push(Self::check_site(project, worker, pc, init, i)?);
        }
        if sites.first().map(|site| site.instruction) != Some(0) {
            return Err("first binding must be a checked Task join await".into());
        }
        let mut task_mask = 0;
        for site in &sites {
            task_mask |= 1 << site.task_slot;
        }
        if slot_types
            .iter()
            .enumerate()
            .any(|(i, slot)| *slot == ResumeSlot::Task && task_mask & (1 << i) == 0)
        {
            return Err("only the awaited Task parameters may be captured".into());
        }
        let mut spills = Vec::new();
        if sites.len() > 1 {
            let mut names = worker
                .params
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            for (i, site) in sites.iter().enumerate() {
                let Stmt::Let {
                    mutable: false,
                    ty: None,
                    ..
                } = &body.stmts[site.instruction]
                else {
                    return Err(
                        "sequential workers require inferred immutable await bindings".into(),
                    );
                };
                let Some(next) = sites.get(i + 1) else {
                    break;
                };
                for statement in &body.stmts[site.instruction..next.instruction] {
                    match statement {
                        Stmt::Expr(_) => {} // closed effects are checked in scoped_failure
                        Stmt::Let { name, mutable: false, ty: None, init, .. } => {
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
                                    if !cloned_capture { return Err("an Arc spill must clone a retained Arc capture".into()); }
                                }
                                _ => return Err("between awaits a spill must be a scalar or integer Arc".into()),
                            }
                            if spills.len() == RESUME_SPILLS {
                                return Err("resumable continuation exceeds twelve spill slots".into());
                            }
                            spills.push(Spill { binding: name.clone(), ty, initialized_by: site.pc });
                        }
                        Stmt::Return { .. } => {
                            return Err("an await after an unconditional return is not a continuation site".into());
                        }
                        _ => return Err("between awaits only straight-line immutable bindings and checked expressions are allowed".into()),
                    }
                }
            }
        }
        Ok(Self {
            sites,
            slots: slot_types,
            spills,
        })
    }

    fn check_site(
        project: &CheckedProject,
        worker: &FnDef,
        pc: ResumePc,
        init: &Expr,
        instruction: usize,
    ) -> Result<ResumeSite, String> {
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
        Ok(ResumeSite {
            pc,
            await_id: init.id,
            task_slot,
            instruction,
        })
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
