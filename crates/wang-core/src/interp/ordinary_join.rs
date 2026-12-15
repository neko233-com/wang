//! Private proof and execution of one ordinary synchronous Join split.
//!
//! No AST is interpreted here. Validate the checked launch and the two real
//! instructions before issuing a scheduler wait. The resumed turn
//! uses the ordinary statement executor for the suffix with its only
//! StdHost. No loaded VM, global, program generation or profile crosses turns.

use super::{executable_body, Call, CallTarget, CheckedProject, Expr, ExprId, ExprKind,
    Flow, FnDef, Res, SendValue, Span, Statement, Type, Value, Vm};
use crate::ast::Stmt;
use crate::host::StdHost;
use crate::ir::Body;
use crate::scheduler::{ordinary_ownership::{Authority, JoinAdmission}, Scheduler};
use crate::source::Diagnostic;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct OrdinaryJoinPlan {
    launch: ExprId,
    pub(crate) admission: JoinAdmission,
    function: String,
    bind_init: ExprId,
    tail: ExprId,
}

impl OrdinaryJoinPlan {
    pub(super) fn prove(project: &CheckedProject, expr: &Expr, admission: JoinAdmission) -> Option<Self> {
        // The suffix runs the sole original worker loader. For this slice
        // there is no reconstructible initialized state to carry across turns.
        if !project.globals.is_empty() || project.checked_task_leaf(expr.id).is_some() {
            return None;
        }
        let call = Call::lower(expr, project.resolutions.get(expr.id as usize)?)?;
        let CallTarget::Builtin("Task.Launch") = call.target else { return None };
        let [reference, task, output] = call.arguments() else { return None };
        let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize) else {
            return None;
        };
        if !matches!(&reference.kind, ExprKind::Ident(_))
            || project.types.get(task.id as usize) != Some(&Type::Task)
            || !project.types.get(output.id as usize).is_some_and(channel_bool)
        {
            return None;
        }
        let f = project.functions.get(&format!("m{module}::{name}"))?;
        if f.module != *module || f.name != *name || project.continuation(&f.key).is_some() {
            return None;
        }
        let (_, _, init, tail) = Self::checked_body(project, f)?;
        Some(Self { launch: expr.id, admission, function: f.key.clone(), bind_init: init, tail })
    }

    fn checked_body<'p>(project: &'p CheckedProject, f: &'p FnDef)
        -> Option<(&'p Body, &'p str, ExprId, ExprId)>
    {
        if f.is_async || f.is_extern || f.is_specialization_template() || f.generic_instance.is_some()
            || !f.type_params.is_empty() || !f.annotations.is_empty()
            || !f.take_params.is_empty() || !f.mutable_params.is_empty() || f.ret != Type::Void
        {
            return None;
        }
        let [(task, Type::Task), (output, ty)] = f.params.as_slice() else { return None };
        if task == output || !channel_bool(ty) {
            return None;
        }
        let [Stmt::Let { name, mutable: false, init: written_init, .. }, Stmt::Expr(written_tail)] =
            f.body.as_ref()?.stmts.as_slice() else { return None };
        let body = executable_body(project, f).ok().flatten()?;
        let [bind, send] = body.executable_prefix() else { return None };
        let Statement::Bind { name: local, init } = &bind.op else { return None };
        let Statement::Evaluate(tail) = &send.op else { return None };
        if body.instructions.len() != 2 || name != local || local == task || local == output
            || init.id != written_init.id || tail.id != written_tail.id
            || project.types.get(init.id as usize) != Some(&Type::Bool)
            || project.types.get(tail.id as usize) != Some(&Type::Void)
        {
            return None;
        }

        // These identifiers are all in the only lexical scope. None in the
        // resolved table is an ordinary local read, never a named global,
        // callback or module reference. Checked IDs select the two operations.
        let projection = |e: &Expr, name: &str, ty: &Type| {
            matches!(&e.kind, ExprKind::Ident(actual) if actual == name)
                && matches!(project.resolutions.get(e.id as usize), Some(Res::None))
                && project.types.get(e.id as usize) == Some(ty)
        };
        let call = Call::lower(init, project.resolutions.get(init.id as usize)?)?;
        let CallTarget::BuiltinMethod { name: "Join", receiver } = call.target else { return None };
        if !call.arguments().is_empty() || !projection(receiver, task, &Type::Task) {
            return None;
        }
        let call = Call::lower(tail, project.resolutions.get(tail.id as usize)?)?;
        let CallTarget::BuiltinMethod { name: "Send", receiver } = call.target else { return None };
        let [value] = call.arguments() else { return None };
        if !projection(receiver, output, ty) || !projection(value, local, &Type::Bool) {
            return None;
        }
        Some((body, local, init.id, tail.id))
    }

    fn rebind<'p>(&self, project: &'p CheckedProject, module: usize, name: &str)
        -> Option<(&'p FnDef, &'p Body, &'p str)>
    {
        let f = project.functions.get(&self.function)?;
        if !project.globals.is_empty() || f.module != module || f.name != name
            || project.continuation(&self.function).is_some()
            || !matches!(project.resolutions.get(self.launch as usize),
                Some(Res::Builtin { name }) if name == "Task.Launch")
        {
            return None;
        }
        let (body, local, init, tail) = Self::checked_body(project, f)?;
        (init == self.bind_init && tail == self.tail).then_some((f, body, local))
    }

    pub(crate) fn matches_job(&self, project: &CheckedProject, module: usize, name: &str) -> bool {
        self.rebind(project, module, name).is_some()
    }
}

fn channel_bool(ty: &Type) -> bool {
    matches!(ty, Type::Channel(element) if **element == Type::Bool)
}

impl Vm<StdHost> {
    pub(crate) fn run_ordinary_join_suffix(
        project: &Arc<CheckedProject>, scheduler: Arc<Scheduler>,
        owner: Authority, task: i64, cancel: Arc<crate::builtins::TaskCancellation>,
        plan: &OrdinaryJoinPlan, module: usize, name: &str, output: SendValue, joined: bool,
    ) -> Result<(), Diagnostic> {
        let Some((f, body, local)) = plan.rebind(project, module, name) else {
            return Err(Diagnostic::error_plain("checked ordinary Join suffix lost its proof"));
        };
        let mut vm = Self::new(StdHost::new());
        vm.attach_scheduler(scheduler);
        vm.mark_worker();
        vm.enter_task(Some(task), cancel);
        vm.load(project.clone(), false).map_err(|errors| {
            errors.into_iter().next().unwrap_or_else(|| Diagnostic::error_plain("Join worker load failed"))
        })?;
        vm.enter_ordinary_worker(owner);


        // No resume operand can call code: the target is already delivered and
        // the only checked suffix reads these two lexical bindings. Use the
        // same cancellation checkpoint, checked Send, and named error frame.
        let mut scope = vec![HashMap::from([
            (f.params[1].0.clone(), output.into_value()), (local.to_owned(), Value::Bool(joined)),
        ])];
        vm.with_named_call(f, module, Span::default(), |vm| {
            vm.check_cancelled(module, body.span)?;
            match vm.exec_stmt(module, &mut scope, &body.instructions[1])? {
                Flow::Normal => Ok(()),
                _ => unreachable!("checked ordinary Join has one expression suffix"),
            }
        }).map_err(|error| error.diagnostic(project))
    }
}

#[cfg(test)]
mod tests;
