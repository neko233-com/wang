//! Typed projection of an existing, still synchronous Task wait.
use crate::{
    ast::{Expr, ExprKind},
    checker::Res,
    types::Type,
    Span,
};

use super::{Call, CallTarget};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskJoinForm {
    MethodReceiver,
    StaticArgument,
}

#[derive(Debug)]
pub struct TaskJoinOperand<'a> {
    pub task: &'a Expr,
    pub join_span: Span,
}

impl TaskJoinForm {
    pub(crate) fn checked_operand<'a>(
        call: &'a Expr,
        types: &[Type],
        resolutions: &[Res],
    ) -> Option<TaskJoinOperand<'a>> {
        Self::classify(call, types, resolutions)?.bind(call)
    }

    pub(super) fn classify(call: &Expr, types: &[Type], resolutions: &[Res]) -> Option<Self> {
        let call = Call::lower(call, resolutions.get(call.id as usize)?)?;
        let (form, operand) = match (call.target, call.arguments()) {
            (
                CallTarget::BuiltinMethod {
                    name: "Join" | "Await",
                    receiver,
                },
                [],
            ) => (Self::MethodReceiver, receiver),
            (CallTarget::Builtin("Task.Join"), [task]) => (Self::StaticArgument, task),
            _ => return None,
        };
        (types.get(operand.id as usize) == Some(&Type::Task)).then_some(form)
    }

    pub(super) fn bind(self, join: &Expr) -> Option<TaskJoinOperand<'_>> {
        let ExprKind::Call { callee, args } = &join.kind else {
            return None;
        };
        let task = match (self, &callee.kind, args.as_slice()) {
            (Self::MethodReceiver, ExprKind::Field { base, .. }, []) => base.as_ref(),
            (Self::StaticArgument, _, [task]) => task,
            _ => return None,
        };
        Some(TaskJoinOperand {
            task,
            join_span: join.span,
        })
    }
}
