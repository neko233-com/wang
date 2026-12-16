//! Ordinary Join through an exact checked Boolean condition. Only StopOn
//! edges are transparent: an earlier operand has been reduced to a Bool,
//! never an arbitrary partially evaluated value, when the next one starts.

use super::{Compute, Inputs, OrdinaryAwaitFrame};
use crate::{ast::{Expr, ExprId}, checker::Res, types::Type};

#[derive(Debug)]
pub(crate) struct OrdinaryAwaitCondition {
    site: ExprId,
    operation: Operation,
}

#[derive(Debug)]
enum Operation {
    Join(OrdinaryAwaitFrame),
    StopOn {
        op: Compute,
        left: ExprId,
        right: ExprId,
        left_wait: Option<Box<OrdinaryAwaitCondition>>,
        right_wait: Option<Box<OrdinaryAwaitCondition>>,
    },
}

pub(crate) enum BoundAwaitCondition<'e, 'p> {
    Join(OrdinaryAwaitFrame),
    StopOn {
        stop: bool,
        left: &'e Expr,
        right: &'e Expr,
        left_wait: Option<&'p OrdinaryAwaitCondition>,
        right_wait: Option<&'p OrdinaryAwaitCondition>,
    },
}

impl OrdinaryAwaitCondition {
    /// Only retain nodes on checked paths to a real Join. Other terms keep
    /// ordinary VM evaluation. The source parser bounds expression height;
    /// this walk does not descend into unrelated call bodies or aggregates.
    pub(crate) fn seal(expr: &Expr, types: &[Type], resolutions: &[Res]) -> Option<Self> {
        if types.get(expr.id as usize) != Some(&Type::Bool) {
            return None;
        }
        let operation = if let Some(frame) = OrdinaryAwaitFrame::seal(expr, types, resolutions) {
            Operation::Join(frame)
        } else {
            let Res::Compute { op } = resolutions.get(expr.id as usize)? else { return None };
            let Inputs::StopOn(_, left, right) = op.bind(expr).ok()? else { return None };
            let left_wait = Self::seal(left, types, resolutions).map(Box::new);
            let right_wait = Self::seal(right, types, resolutions).map(Box::new);
            if left_wait.is_none() && right_wait.is_none() {
                return None;
            }
            Operation::StopOn { op: *op, left: left.id, right: right.id, left_wait, right_wait }
        };
        Some(Self { site: expr.id, operation })
    }

    pub(crate) fn bind<'e, 'p>(&'p self, expr: &'e Expr) -> Option<BoundAwaitCondition<'e, 'p>> {
        if self.site != expr.id {
            return None;
        }
        match &self.operation {
            Operation::Join(frame) => {
                frame.bind(expr)?;
                Some(BoundAwaitCondition::Join(*frame))
            }
            Operation::StopOn { op, left, right, left_wait, right_wait } => {
                let Inputs::StopOn(stop, lhs, rhs) = op.bind(expr).ok()? else { return None };
                if *left != lhs.id || *right != rhs.id {
                    return None;
                }
                Some(BoundAwaitCondition::StopOn {
                    stop, left: lhs, right: rhs,
                    left_wait: left_wait.as_deref(), right_wait: right_wait.as_deref(),
                })
            }
        }
    }
}
