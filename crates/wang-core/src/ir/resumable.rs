//! Shared checked descriptor for the first (and only) suspension in an
//! explicitly launched asynchronous worker. Not a persisted frame ABI.
use crate::{
    ast::{Expr, ExprId, ExprKind, Stmt},
    checker::{CheckedProject, FnDef, Res},
    types::Type,
};

use super::Inputs;

pub const RESUME_SLOTS: usize = 4;
pub const MAX_RESUMABLE_TASKS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeSlot {
    Scalar,
    Task,
    Channel,
    RetainedArc,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContinuationPlan {
    pub await_id: ExprId,
    pub task_slot: usize,
    pub slots: Vec<ResumeSlot>,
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
    pub(crate) fn check(project: &CheckedProject, worker: &FnDef) -> Result<Self, String> {
        let body = worker.body.as_ref().ok_or("worker has no body")?;
        let Some(Stmt::Let { init, .. }) = body.stmts.first() else {
            return Err("first statement must bind a checked Task join await".into());
        };
        if project.types[init.id as usize] != Type::Bool {
            return Err("first binding must be a checked Task join await".into());
        }
        let Res::Compute { op } = project.resolutions[init.id as usize] else {
            return Err("first binding must be a checked Task join await".into());
        };
        let Inputs::AwaitTaskJoin(join) = op.bind(init)? else {
            return Err("first binding must be a checked Task join await".into());
        };
        let ExprKind::Ident(name) = &join.task.kind else {
            return Err("awaited Task must be a captured parameter".into());
        };
        let task_slot = worker
            .params
            .iter()
            .position(|(param, ty)| param == name && *ty == Type::Task)
            .ok_or("awaited Task must be a captured parameter")?;
        let slots = worker
            .params
            .iter()
            .map(|(_, ty)| {
                Self::slot(ty).ok_or_else(|| format!("unsupported resumable capture type {ty}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if slots
            .iter()
            .filter(|slot| **slot == ResumeSlot::Task)
            .count()
            != 1
        {
            return Err("only the awaited Task itself may be captured".into());
        }
        if slots.len() > RESUME_SLOTS {
            return Err("resumable capture exceeds four slots".into());
        }
        Ok(Self {
            await_id: init.id,
            task_slot,
            slots,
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

    /// Staged native slots never have to be unwound if a later capture fails:
    /// no capture expression can call, transfer, allocate or trap. Retain only
    /// after all the raw capture values have been read.
    pub(crate) fn pure_capture(expr: &Expr, res: &Res) -> bool {
        matches!(
            (&expr.kind, res),
            (ExprKind::Ident(_), Res::None)
                | (ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_), _)
        )
    }
}
