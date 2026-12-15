//! A single checked ordinary receive followed by a nonblocking relay. This
//! certifies exact resolved lexical operations; it is not general async IR.

use super::{Flow, SendValue, Vm};
use crate::ast::{Expr, ExprId, ExprKind, Stmt};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::host::StdHost;
use crate::ir::{executable_body, Body, Call, CallTarget, ChannelTransferCall, ChannelTransferOp, Statement};
use crate::scheduler::{ordinary_ownership::Authority, Scheduler};
use crate::source::{Diagnostic, Span};
use crate::types::{IntTy, Type};
use crate::value::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub(crate) struct OrdinaryReceivePlan {
    launch: ExprId,
    worker: String,
    binding: ExprId,
    suffix: ExprId,
}

fn int_channel(ty: &Type) -> bool {
    matches!(ty, Type::Channel(element) if **element == Type::Int(IntTy::I64))
}

impl OrdinaryReceivePlan {
    pub(super) fn prove(project: &CheckedProject, expr: &Expr) -> Option<Self> {
        if !project.globals.is_empty() || project.checked_task_leaf(expr.id).is_some() {
            return None;
        }
        let call = Call::lower(expr, project.resolutions.get(expr.id as usize)?)?;
        let CallTarget::Builtin("Task.Launch") = call.target else { return None };
        let [function, input, output] = call.arguments() else { return None };
        let Res::FnRef { module, name } = project.resolutions.get(function.id as usize)? else {
            return None;
        };
        if !matches!(&function.kind, ExprKind::Ident(_))
            || !project.types.get(input.id as usize).is_some_and(int_channel)
            || !project.types.get(output.id as usize).is_some_and(int_channel)
        {
            return None;
        }
        let f = project.functions.get(&format!("m{module}::{name}"))?;
        if f.module != *module || f.name != *name {
            return None;
        }
        let (_, _, init, tail) = Self::body(project, f)?;
        Some(Self { launch: expr.id, worker: f.key.clone(), binding: init.id, suffix: tail.id })
    }

    fn body<'p>(project: &'p CheckedProject, f: &'p FnDef)
        -> Option<(&'p Body, &'p str, &'p Expr, &'p Expr)>
    {
        if f.is_async || f.is_extern || f.is_specialization_template() || f.generic_instance.is_some()
            || !f.type_params.is_empty() || !f.annotations.is_empty() || !f.take_params.is_empty()
            || !f.mutable_params.is_empty() || f.ret != Type::Void
            || project.continuation(&f.key).is_some()
        {
            return None;
        }
        let [(input, in_ty), (output, out_ty)] = f.params.as_slice() else { return None };
        if input == output || !int_channel(in_ty) || !int_channel(out_ty) {
            return None;
        }
        let [Stmt::Let { name, mutable: false, init: written, .. }, Stmt::Expr(written_tail)] =
            f.body.as_ref()?.stmts.as_slice() else { return None };
        let body = executable_body(project, f).ok().flatten()?;
        let [bind, send] = body.executable_prefix() else { return None };
        let Statement::Bind { name: local, init } = &bind.op else { return None };
        let Statement::Evaluate(tail) = &send.op else { return None };
        if body.instructions.len() != 2 || name != local || local == input || local == output
            || init.id != written.id || tail.id != written_tail.id
            || project.types.get(init.id as usize) != Some(&Type::Int(IntTy::I64))
            || project.types.get(tail.id as usize) != Some(&Type::Bool)
        {
            return None;
        }
        let local_read = |expr: &Expr, name: &str, ty: &Type| {
            matches!(&expr.kind, ExprKind::Ident(found) if found == name)
                && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
                && project.types.get(expr.id as usize) == Some(ty)
        };
        let recv = Call::lower(init, project.resolutions.get(init.id as usize)?)?;
        let CallTarget::BuiltinMethod { name: "Receive", receiver } = recv.target else { return None };
        if !recv.arguments().is_empty() || !local_read(receiver, input, in_ty) {
            return None;
        }
        let emit = Call::lower(tail, project.resolutions.get(tail.id as usize)?)?;
        let transfer = ChannelTransferCall::checked(
            emit, &project.types, project.types.get(tail.id as usize),
        ).ok().flatten()?;
        let [value] = transfer.args else { return None };
        if transfer.op != ChannelTransferOp::TrySend || !local_read(transfer.receiver, output, out_ty)
            || !local_read(value, local, &Type::Int(IntTy::I64))
        {
            return None;
        }
        Some((body, local, init, tail))
    }

    fn rebind<'p>(&self, project: &'p CheckedProject, module: usize, name: &str)
        -> Option<(&'p FnDef, &'p Body, &'p str, &'p Expr)>
    {
        let f = project.functions.get(&self.worker)?;
        if !project.globals.is_empty() || f.module != module || f.name != name
            || !matches!(project.resolutions.get(self.launch as usize),
                Some(Res::Builtin { name }) if name == "Task.Launch")
        {
            return None;
        }
        let (body, local, init, tail) = Self::body(project, f)?;
        (init.id == self.binding && tail.id == self.suffix).then_some((f, body, local, init))
    }

    pub(crate) fn matches_job(&self, project: &CheckedProject, module: usize, name: &str) -> bool {
        self.rebind(project, module, name).is_some()
    }
}

pub(crate) enum Delivery {
    Value(i64),
    Closed,
    Invalid,
}

impl Vm<StdHost> {
    pub(crate) fn run_ordinary_receive_suffix(
        project: &Arc<CheckedProject>, scheduler: Arc<Scheduler>, owner: Authority,
        task: i64, cancel: Arc<crate::builtins::TaskCancellation>, plan: &OrdinaryReceivePlan,
        module: usize, name: &str, output: SendValue, delivery: Delivery,
    ) -> Result<(), Diagnostic> {
        let Some((f, body, local, init)) = plan.rebind(project, module, name) else {
            return Err(Diagnostic::error_plain("checked ordinary Receive suffix lost its proof"));
        };
        let mut vm = Self::new(StdHost::new());
        vm.attach_scheduler(scheduler);
        vm.mark_worker();
        vm.enter_task(Some(task), cancel);
        vm.load(project.clone(), false).map_err(|errors| {
            errors.into_iter().next().unwrap_or_else(|| Diagnostic::error_plain("Receive worker load failed"))
        })?;
        vm.enter_ordinary_worker(owner);
        let mut scope = vec![HashMap::from([(f.params[1].0.clone(), output.into_value())])];
        vm.with_named_call(f, module, Span::default(), |vm| {
            let word = match delivery {
                Delivery::Value(word) => word,
                Delivery::Closed => return Err(super::RuntimeError::new(module, init.span, "channel is closed for receive")),
                Delivery::Invalid => return Err(super::RuntimeError::new(module, init.span, "invalid checked Channel<int64> payload")),
            };
            vm.check_cancelled(module, body.span)?;
            scope[0].insert(local.to_owned(), Value::Int(word));
            match vm.exec_stmt(module, &mut scope, &body.instructions[1])? {
                Flow::Normal => Ok(()),
                _ => unreachable!("checked ordinary Receive has one expression suffix"),
            }
        }).map_err(|error| error.diagnostic(project))
    }
}
