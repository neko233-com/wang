//! Checked Boolean continuation paths in an ordinary control condition.
//! Operator nodes share the same ordered operand identity certificate.

use super::{Compute, Inputs, OrdinaryAwaitFrame};
use crate::{ast::{BinOp, Expr, ExprId, UnOp}, checker::Res, types::Type};

#[derive(Debug)]
pub(crate) struct OrdinaryAwaitCondition {
    site: ExprId,
    operation: Operation,
}

#[derive(Debug)]
enum Operation {
    Join(OrdinaryAwaitFrame),
    Compute { op: Compute, operands: [Option<Operand>; 2] },
}

#[derive(Debug)]
struct Operand {
    site: ExprId,
    awaited: Option<Box<OrdinaryAwaitCondition>>,
}

pub(crate) enum BoundAwaitCondition<'e, 'p> {
    Join(OrdinaryAwaitFrame),
    Compute { inputs: Inputs<'e>, awaited: [Option<&'p OrdinaryAwaitCondition>; 2] },
}

impl OrdinaryAwaitCondition {
    fn operands<'e>(inputs: &Inputs<'e>) -> Option<[Option<&'e Expr>; 2]> {
        match inputs {
            Inputs::Unary(UnOp::Not, inner) => Some([Some(*inner), None]),
            Inputs::StopOn(_, left, right)
            | Inputs::Binary(BinOp::Eq | BinOp::Ne, left, right) =>
                Some([Some(*left), Some(*right)]),
            _ => None,
        }
    }

    /// Retain only checked Boolean paths to a direct ordinary Join.
    /// Other terms keep ordinary VM evaluation. The parser bounds expression
    /// height; we never descend into a different call body or value graph here.
    pub(crate) fn seal(expr: &Expr, types: &[Type], resolutions: &[Res]) -> Option<Self> {
        if types.get(expr.id as usize) != Some(&Type::Bool) {
            return None;
        }
        let operation = if let Some(frame) = OrdinaryAwaitFrame::seal(expr, types, resolutions) {
            Operation::Join(frame)
        } else {
            let Res::Compute { op } = resolutions.get(expr.id as usize)? else { return None };
            let inputs = op.bind(expr).ok()?;
            let expressions = Self::operands(&inputs)?;
            if expressions.iter().flatten().any(|expr| types.get(expr.id as usize) != Some(&Type::Bool)) {
                return None;
            }
            let operands = expressions.map(|term| term.map(|term| Operand {
                site: term.id,
                awaited: Self::seal(term, types, resolutions).map(Box::new),
            }));
            if operands.iter().flatten().all(|operand| operand.awaited.is_none()) {
                return None;
            }
            Operation::Compute { op: *op, operands }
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
            Operation::Compute { op, operands } => {
                let inputs = op.bind(expr).ok()?;
                let actual = Self::operands(&inputs)?;
                if operands.iter().map(|operand| operand.as_ref().map(|operand| operand.site))
                    .ne(actual.map(|expr| expr.map(|expr| expr.id)))
                {
                    return None;
                }
                let awaited = std::array::from_fn(|index| operands[index].as_ref()
                    .and_then(|operand| operand.awaited.as_deref()));
                Some(BoundAwaitCondition::Compute { inputs, awaited })
            }
        }
    }
}
