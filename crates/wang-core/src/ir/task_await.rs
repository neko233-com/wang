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

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrdinaryAwaitFrame {
    site: crate::ast::ExprId,
    form: TaskJoinForm,
    task: crate::ast::ExprId,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl OrdinaryAwaitFrame {
    // Seal the exact Join identity. The enclosing checked instruction
    // separately proves which evaluated roots are live.
    pub(crate) fn seal(expr: &Expr, types: &[Type], resolutions: &[Res]) -> Option<Self> {
        let Res::Compute { op } = resolutions.get(expr.id as usize)? else { return None };
        let super::Code::AwaitTaskJoin(form) = op.code else { return None };
        let super::Inputs::AwaitTaskJoin(join) = op.bind(expr).ok()? else { return None };
        if types.get(join.task.id as usize) != Some(&Type::Task) {
            return None;
        }
        Some(Self { site: expr.id, form, task: join.task.id })
    }

    pub(crate) fn bind(self, expr: &Expr) -> Option<TaskJoinOperand<'_>> {
        let ExprKind::Await(inner) = &expr.kind else { return None };
        let join = self.form.bind(inner)?;
        (self.site == expr.id && self.task == join.task.id).then_some(join)
    }
}

/// The complete outer evaluation is a resolved Wang free call. Its first
/// unfinished argument is the certified Join; operands before it are held
/// by the evaluator, not by the lexical environment.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrdinaryAwaitCall {
    call: crate::ast::ExprId,
    target: usize,
    arity: usize,
    index: usize,
    join: OrdinaryAwaitFrame,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl OrdinaryAwaitCall {
    fn target(call: Call<'_>) -> Option<usize> {
        match call.target {
            CallTarget::Function { module, is_extern: false, .. }
                if !call.requires_checked_direct_call() => Some(module),
            _ => None,
        }
    }

    pub(crate) fn seal(expr: &Expr, types: &[Type], resolutions: &[Res]) -> Option<Self> {
        if matches!(types.get(expr.id as usize)?, Type::TaskResult(_)) {
            return None;
        }
        let call = Call::lower(expr, resolutions.get(expr.id as usize)?)?;
        let target = Self::target(call)?;
        let mut joins = call.arguments().iter().enumerate().filter_map(|(index, arg)| {
            if types.get(arg.id as usize) != Some(&Type::Bool) {
                return None;
            }
            OrdinaryAwaitFrame::seal(arg, types, resolutions).map(|join| (index, join))
        });
        let (index, join) = joins.next()?;
        if index == 0 || joins.next().is_some() {
            return None;
        }
        Some(Self { call: expr.id, target, arity: call.arguments().len(), index, join })
    }

    pub(crate) fn bind(self, expr: &Expr, call: Call<'_>) -> Option<(usize, OrdinaryAwaitFrame)> {
        if self.call != expr.id || Self::target(call)? != self.target
            || call.arguments().len() != self.arity
        {
            return None;
        }
        self.join.bind(call.arguments().get(self.index)?)?;
        Some((self.index, self.join))
    }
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
