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

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum OrdinaryAwaitOperand {
    Join(OrdinaryAwaitFrame),
    Bridge(OrdinaryAwaitBridge),
}

/// A same-stack await of an exact direct call. This binds the call site, not
/// its ability to block. That additional proof comes from its checked body.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrdinaryAwaitBridge {
    site: crate::ast::ExprId,
    inner: crate::ast::ExprId,
    target: usize,
    task: crate::ast::ExprId,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl OrdinaryAwaitBridge {
    pub(crate) fn seal(expr: &Expr, types: &[Type], resolutions: &[Res]) -> Option<Self> {
        let Res::Compute { op } = resolutions.get(expr.id as usize)? else { return None };
        let super::Inputs::AwaitSync(inner) = op.bind(expr).ok()? else { return None };
        let call = Call::lower(inner, resolutions.get(inner.id as usize)?)?;
        let target = OrdinaryAwaitCall::target(call)?;
        let [task] = call.arguments() else { return None };
        if types.get(task.id as usize) != Some(&Type::Task) {
            return None;
        }
        Some(Self { site: expr.id, inner: inner.id, target, task: task.id })
    }

    pub(crate) fn bind<'a>(
        self,
        expr: &'a Expr,
        resolutions: &'a [Res],
    ) -> Option<(usize, &'a str, &'a Expr, Span)> {
        let ExprKind::Await(inner) = &expr.kind else { return None };
        let call = Call::lower(inner, resolutions.get(inner.id as usize)?)?;
        let CallTarget::Function { name, .. } = call.target else { return None };
        let [task] = call.arguments() else { return None };
        (self.site == expr.id && self.inner == inner.id && self.task == task.id
            && OrdinaryAwaitCall::target(call)? == self.target).then_some((self.target, name, task, inner.span))
    }
}

/// The complete outer evaluation is a resolved Wang free call. Its first
/// unfinished argument is a certified Join or a checked bridge candidate.
/// Operands before it are held by the evaluator, not the lexical environment.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrdinaryAwaitCall {
    call: crate::ast::ExprId,
    target: usize,
    arity: usize,
    index: usize,
    awaited: OrdinaryAwaitOperand,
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
        // Preserve the existing direct Join proof even when a different
        // argument is a same-stack await candidate.
        let (index, awaited) = if let Some((index, join)) = joins.next() {
            if joins.next().is_some() {
                return None;
            }
            (index, OrdinaryAwaitOperand::Join(join))
        } else {
            let mut bridges = call.arguments().iter().enumerate().filter_map(|(index, arg)| {
                if types.get(arg.id as usize) != Some(&Type::Bool) {
                    return None;
                }
                OrdinaryAwaitBridge::seal(arg, types, resolutions).map(|bridge| (index, bridge))
            });
            let (index, bridge) = bridges.next()?;
            if bridges.next().is_some() {
                return None;
            }
            (index, OrdinaryAwaitOperand::Bridge(bridge))
        };
        (index != 0).then_some(Self { call: expr.id, target, arity: call.arguments().len(), index, awaited })
    }

    pub(crate) fn bind(self, expr: &Expr, call: Call<'_>) -> Option<(usize, OrdinaryAwaitOperand)> {
        if self.call != expr.id || Self::target(call)? != self.target
            || call.arguments().len() != self.arity
        {
            return None;
        }
        let selected = call.arguments().get(self.index)?;
        match self.awaited {
            OrdinaryAwaitOperand::Join(join) => { join.bind(selected)?; }
            OrdinaryAwaitOperand::Bridge(bridge) if bridge.site == selected.id => {}
            OrdinaryAwaitOperand::Bridge(_) => return None,
        }
        Some((self.index, self.awaited))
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
