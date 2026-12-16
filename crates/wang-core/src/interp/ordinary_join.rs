//! Checked execution of a bounded ordinary Join split.
//!
//! A parked turn owns its original checked program and receipts, not a VM
//! stack. The resume PC and optional scalar carry rebind to the same body.

use super::{executable_body, Call, CallTarget, CheckedProject, Expr, ExprId, ExprKind,
    Flow, FnDef, Res, SendValue, Span, Statement, Type, Value, Vm};
use crate::ast::{BinOp, Stmt};
use crate::host::StdHost;
use crate::ir::{Body, Code, TaskJoinForm};
use crate::scheduler::{ordinary_ownership::{Authority, JoinAdmission}, Scheduler};
use crate::source::Diagnostic;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct BoolShape {
    saved_site: ExprId,
    merged_site: ExprId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FrameShape {
    wait_pc: usize,
    resume_pc: usize,
    wait_site: ExprId,
    send_site: ExprId,
    carry: Option<BoolShape>,
}

pub(crate) enum JoinCarry {
    Empty,
    Bool(bool),
}

struct CheckedBody<'p> {
    body: &'p Body,
    joined: &'p str,
    saved: Option<&'p str>,
    shape: FrameShape,
}

#[derive(Debug)]
pub(crate) struct OrdinaryJoinPlan {
    generation: Weak<CheckedProject>,
    launch: ExprId,
    pub(crate) admission: JoinAdmission,
    function: String,
    frame: FrameShape,
}

impl OrdinaryJoinPlan {
    pub(super) fn prove(project: &Arc<CheckedProject>, expr: &Expr, admission: JoinAdmission) -> Option<Self> {
        if !project.globals.is_empty() || project.checked_task_leaf(expr.id).is_some() {
            return None;
        }
        let call = Call::lower(expr, project.resolutions.get(expr.id as usize)?)?;
        let CallTarget::Builtin("Task.Launch") = call.target else { return None };
        let [reference, task, output, rest @ ..] = call.arguments() else { return None };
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
        let frame = Self::checked_body(project, f)?.shape;
        match (frame.carry, rest) {
            (None, []) => {}
            (Some(_), [seed]) if admission == JoinAdmission::FreshMainOnly
                && project.types.get(seed.id as usize) == Some(&Type::Bool) => {}
            _ => return None,
        }
        Some(Self {
            generation: Arc::downgrade(project), launch: expr.id,
            admission, function: f.key.clone(), frame,
        })
    }

    fn checked_body<'p>(project: &'p CheckedProject, f: &'p FnDef) -> Option<CheckedBody<'p>> {
        if f.is_async || f.is_extern || f.is_specialization_template() || f.generic_instance.is_some()
            || !f.type_params.is_empty() || !f.annotations.is_empty()
            || !f.take_params.is_empty() || !f.mutable_params.is_empty() || f.ret != Type::Void
        {
            return None;
        }
        let [(task, Type::Task), (output, ty), parameters @ ..] = f.params.as_slice() else { return None };
        if task == output || !channel_bool(ty) {
            return None;
        }
        let written = f.body.as_ref()?.stmts.as_slice();
        let body = executable_body(project, f).ok()??;
        let projected = body.executable_prefix();
        if projected.len() != body.instructions.len() || projected.len() != written.len() {
            return None;
        }
        let wait_pc = match (parameters, projected.len()) {
            ([], 2) => 0,
            ([(_, Type::Bool)], 4) => 1,
            _ => return None,
        };
        let resume_pc = wait_pc + 1;
        let (joined, init) = immutable_bind(&written[wait_pc], &projected[wait_pc].op)?;
        if joined == task || joined == output
            || project.types.get(init.id as usize) != Some(&Type::Bool)
        {
            return None;
        }
        let join = TaskJoinForm::checked_operand(init, &project.types, &project.resolutions)?;
        if !local_read(project, join.task, task, &Type::Task) {
            return None;
        }

        let (carry, saved, sent) = if let [(seed, Type::Bool)] = parameters {
            let (saved, seed_use) = immutable_bind(&written[0], &projected[0].op)?;
            let (merged, compare) = immutable_bind(&written[resume_pc], &projected[resume_pc].op)?;
            let names = [task.as_str(), output.as_str(), seed.as_str(), saved, joined, merged];
            let ExprKind::Binary { op: BinOp::Eq, left, right } = &compare.kind else { return None };
            if names.iter().enumerate().any(|(i, name)| names[..i].contains(name))
                || !local_read(project, seed_use, seed, &Type::Bool)
                || !local_read(project, left, saved, &Type::Bool)
                || !local_read(project, right, joined, &Type::Bool)
                || project.types.get(compare.id as usize) != Some(&Type::Bool)
                || !matches!(project.resolutions.get(compare.id as usize),
                    Some(Res::Compute { op }) if op.code == Code::Binary(BinOp::Eq) && op.integer.is_none())
            {
                return None;
            }
            (Some(BoolShape { saved_site: seed_use.id, merged_site: compare.id }), Some(saved), merged)
        } else {
            (None, None, joined)
        };
        let Stmt::Expr(written_send) = written.last()? else { return None };
        let Statement::Evaluate(tail) = &projected.last()?.op else { return None };
        if tail.id != written_send.id || project.types.get(tail.id as usize) != Some(&Type::Void) {
            return None;
        }
        let call = Call::lower(tail, project.resolutions.get(tail.id as usize)?)?;
        let CallTarget::BuiltinMethod { name: "Send", receiver } = call.target else { return None };
        let [value] = call.arguments() else { return None };
        if !local_read(project, receiver, output, ty) || !local_read(project, value, sent, &Type::Bool) {
            return None;
        }
        let shape = FrameShape { wait_pc, resume_pc, wait_site: init.id, send_site: tail.id, carry };
        Some(CheckedBody { body, joined, saved, shape })
    }

    fn rebind<'p>(&self, project: &'p CheckedProject, module: usize, name: &str)
        -> Option<(&'p FnDef, CheckedBody<'p>)>
    {
        if !std::ptr::eq(self.generation.as_ptr(), project) { return None; }
        let f = project.functions.get(&self.function)?;
        if !project.globals.is_empty() || f.module != module || f.name != name
            || project.continuation(&self.function).is_some()
            || !matches!(project.resolutions.get(self.launch as usize),
                Some(Res::Builtin { name }) if name == "Task.Launch")
        {
            return None;
        }
        let proved = Self::checked_body(project, f)?;
        (proved.shape == self.frame).then_some((f, proved))
    }

    pub(crate) fn matches_job(&self, project: &CheckedProject, module: usize, name: &str) -> bool {
        self.rebind(project, module, name).is_some()
    }

    pub(crate) fn capture(&self, operands: &[SendValue]) -> Option<JoinCarry> {
        match (self.frame.carry, operands) {
            (None, []) => Some(JoinCarry::Empty),
            (Some(_), [SendValue::Bool(saved)]) => Some(JoinCarry::Bool(*saved)),
            _ => None,
        }
    }
}

fn immutable_bind<'p>(written: &'p Stmt, executable: &'p Statement) -> Option<(&'p str, &'p Expr)> {
    let Stmt::Let { name, mutable: false, init: source, .. } = written else { return None };
    let Statement::Bind { name: lowered, init } = executable else { return None };
    (name == lowered && source.id == init.id).then_some((lowered.as_str(), init))
}

fn local_read(project: &CheckedProject, expr: &Expr, name: &str, value: &Type) -> bool {
    matches!(&expr.kind, ExprKind::Ident(actual) if actual == name)
        && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
        && project.types.get(expr.id as usize) == Some(value)
}

fn channel_bool(ty: &Type) -> bool {
    matches!(ty, Type::Channel(element) if **element == Type::Bool)
}

impl Vm<StdHost> {
    pub(crate) fn run_ordinary_join_suffix(
        project: &Arc<CheckedProject>, scheduler: Arc<Scheduler>,
        owner: Authority, task: i64, cancel: Arc<crate::builtins::TaskCancellation>,
        plan: &OrdinaryJoinPlan, module: usize, name: &str, output: SendValue,
        carry: JoinCarry, joined: bool,
    ) -> Result<(), Diagnostic> {
        let missing = || Diagnostic::error_plain("checked ordinary Join suffix lost its proof");
        let (f, proved) = plan.rebind(project, module, name).ok_or_else(missing)?;
        let saved = match (proved.saved, carry) {
            (None, JoinCarry::Empty) => None,
            (Some(local), JoinCarry::Bool(word)) => Some((local.to_owned(), Value::Bool(word))),
            _ => return Err(missing()),
        };
        let mut vm = Self::new(StdHost::new());
        vm.attach_scheduler(scheduler);
        vm.mark_worker();
        vm.enter_task(Some(task), cancel);
        vm.load(project.clone(), false).map_err(|errors| {
            errors.into_iter().next().unwrap_or_else(|| Diagnostic::error_plain("Join worker load failed"))
        })?;
        vm.enter_ordinary_worker(owner);

        let mut scope = vec![HashMap::from([
            (f.params[1].0.clone(), output.into_value()),
            (proved.joined.to_owned(), Value::Bool(joined)),
        ])];
        if let Some((name, value)) = saved { scope[0].insert(name, value); }
        vm.with_named_call(f, module, Span::default(), |vm| {
            vm.check_cancelled(module, proved.body.span)?;
            for instruction in &proved.body.instructions[proved.shape.resume_pc..] {
                match vm.exec_stmt(module, &mut scope, instruction)? {
                    Flow::Normal => {}
                    _ => unreachable!("checked ordinary Join suffix contains only a scalar bind and Send"),
                }
            }
            Ok(())
        }).map_err(|error| error.diagnostic(project))
    }
}

#[cfg(test)]
mod tests;
