//! Checked shape of the bounded Task-join machine. Not a persisted frame ABI.
use crate::{
    ast::{Expr, ExprId, ExprKind, Stmt},
    checker::{CheckedProject, FnDef, Res},
    types::Type,
};

use super::{Call, CallTarget, Inputs};

pub const RESUME_SLOTS: usize = 4;
pub const RESUME_SPILLS: usize = 3;
pub const MAX_RESUMABLE_TASKS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeSlot {
    Scalar,
    Task,
    Channel,
    RetainedArc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ResumePc {
    First = 1,
    Second = 2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumeSite {
    pub await_id: ExprId,
    pub instruction: usize,
    pub task_slot: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spill {
    pub binding: String,
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContinuationPlan {
    pub first: ResumeSite,
    pub second: Option<ResumeSite>,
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
        match pc {
            ResumePc::First => Some(&self.first),
            ResumePc::Second => self.second.as_ref(),
        }
    }

    pub(crate) fn check(project: &CheckedProject, worker: &FnDef) -> Result<Self, String> {
        let body = worker.body.as_ref().ok_or("worker has no body")?;
        let Some(Stmt::Let {
            name,
            mutable,
            init,
            ty: first_annotation,
            ..
        }) = body.stmts.first()
        else {
            return Err("first statement must bind a checked Task join await".into());
        };
        let first = Self::check_site(project, worker, init, 0)?;
        let next = body
            .stmts
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(i, stmt)| match stmt {
                Stmt::Let {
                    init,
                    mutable: false,
                    ty,
                    ..
                } if matches!(init.kind, ExprKind::Await(_)) => Some((i, init, ty)),
                _ => None,
            });
        let mut spills = Vec::new();
        let second = if let Some((i, init, second_annotation)) = next {
            if *mutable || first_annotation.is_some() || second_annotation.is_some() {
                return Err("two-await workers require inferred immutable await bindings".into());
            }
            let site = Self::check_site(project, worker, init, i)?;
            if site.task_slot == first.task_slot {
                return Err("two awaits require two captured Task parameters (the handles may be identical)".into());
            }
            let mut names = worker
                .params
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            if !names.insert(name.as_str()) {
                return Err("continuation binding shadows a capture".into());
            }
            spills.push(Spill {
                binding: name.clone(),
                ty: Type::Bool,
            });
            let mut have_scalar = false;
            let mut have_arc = false;
            for statement in &body.stmts[1..i] {
                match statement {
                    Stmt::Expr(_) => {} // checked closed effects by scoped_failure
                    Stmt::Let { name, mutable: false, ty: None, init, .. } => {
                        if !names.insert(name.as_str()) {
                            return Err("middle binding shadows a capture or local".into());
                        }
                        let ty = &project.types[init.id as usize];
                        match Self::slot(ty) {
                            Some(ResumeSlot::Scalar) if !have_scalar => have_scalar = true,
                            Some(ResumeSlot::RetainedArc) if !have_arc => {
                                let call = Call::lower(init, &project.resolutions[init.id as usize]);
                                let cloned_capture = call.is_some_and(|call| {
                                    matches!(call.target, CallTarget::BuiltinMethod { name: "Clone", receiver }
                                        if matches!(&receiver.kind, ExprKind::Ident(receiver)
                                            if worker.params.iter().any(|(param, param_ty)| param == receiver && param_ty == ty)))
                                });
                                if !cloned_capture {
                                    return Err("an Arc spill must clone a retained Arc capture".into());
                                }
                                have_arc = true;
                            }
                            _ => return Err("between awaits only one immutable scalar and one integer Arc spill are allowed".into()),
                        }
                        spills.push(Spill { binding: name.clone(), ty: ty.clone() });
                    }
                    _ => return Err("between awaits only straight-line immutable bindings and checked expressions are allowed".into()),
                }
            }
            Some(site)
        } else {
            None
        };
        let slots = worker
            .params
            .iter()
            .map(|(_, ty)| {
                Self::slot(ty).ok_or_else(|| format!("unsupported resumable capture type {ty}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let task_count = slots.iter().filter(|s| **s == ResumeSlot::Task).count();
        if second.is_none() && task_count != 1 {
            return Err("only the awaited Task itself may be captured".into());
        }
        if second.is_some() && task_count != 2 {
            return Err("two-await workers capture only the two awaited Tasks".into());
        }
        if slots.len() > RESUME_SLOTS || spills.len() > RESUME_SPILLS {
            return Err("resumable capture exceeds fixed slots".into());
        }
        Ok(Self {
            first,
            second,
            slots,
            spills,
        })
    }

    fn check_site(
        project: &CheckedProject,
        worker: &FnDef,
        init: &Expr,
        instruction: usize,
    ) -> Result<ResumeSite, String> {
        let error = if instruction == 0 {
            "first binding must be a checked Task join await"
        } else {
            "second binding must be a checked Task join await"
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
