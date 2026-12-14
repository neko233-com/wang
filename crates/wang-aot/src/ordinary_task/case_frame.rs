//! Only the checked PC0 local deadline -> PC1 Join -> Stop. This is not
//! permission to run legacy frame graphs, helper calls or arbitrary tails.
use super::{call, local, observable};
use crate::{types, AotCompiler, FnState, FunctionBuilder, InstBuilder, Value};
use cranelift_module::Module;
use std::collections::HashMap;
use wang_core::ast::{Expr, ExprId, ExprKind};
use wang_core::checker::{CheckedProject, Res};
use wang_core::ir::{
    executable_body, Body, CallTarget, Inputs, ResumeEdge, ResumePc, ResumeRegion, ResumeSlot,
    Statement, RESUME_PRODUCED_DEADLINE,
};
use wang_core::types::{IntTy, Type};

#[derive(PartialEq, Eq)]
pub(super) struct FrameSite {
    key: String,
    target: ExprId,
    capture: ExprId,
    producer: ExprId,
    delay: ExprId,
    wait: ExprId,
    join: ExprId,
    receiver: ExprId,
}

fn print_only(p: &CheckedProject, body: &Body) -> Option<()> {
    for i in &body.instructions {
        let Statement::Evaluate(expr) = &i.op else { return None };
        observable(p, expr, false)?;
    }
    Some(())
}

impl FrameSite {
    pub(super) fn record(
        p: &CheckedProject, locals: &HashMap<&str, &Type>, expr: &Expr,
    ) -> Option<Self> {
        let site = Self::project(p, expr)?;
        let [_, capture] = call(p, expr)?.arguments() else { return None };
        match &capture.kind {
            ExprKind::Int(n) if i32::try_from(*n).is_ok() => {}
            ExprKind::Ident(_) if matches!(locals.get(local(p, capture)?).copied()?,
                Type::Int(IntTy::I32) | Type::LitInt(_)) => {}
            _ => return None,
        }
        Some(site)
    }

    fn project(p: &CheckedProject, expr: &Expr) -> Option<Self> {
        let launch = call(p, expr)?;
        let (CallTarget::Builtin("Task.LaunchResumable"), [target, capture]) =
            (launch.target, launch.arguments()) else { return None };
        let Res::FnRef { module, name } = p.resolutions.get(target.id as usize)? else { return None };
        let key = format!("m{module}::{name}");
        let worker = p.functions.get(&key)?;
        let [(param, Type::Int(IntTy::I32))] = worker.params.as_slice() else { return None };
        let Type::Fn(params, ret) = p.types.get(target.id as usize)? else { return None };
        if worker.key != key || worker.module != *module || &worker.name != name
            || !worker.is_async || worker.is_extern || worker.is_pub || worker.ret != Type::Void
            || !worker.type_params.is_empty() || !worker.take_params.is_empty()
            || !worker.mutable_params.is_empty() || worker.generic_instance.is_some()
            || worker.is_specialization_template() || crate::is_method_key(&key)
            || !p.may_unwind_fallible_task(&key) || **ret != Type::Void
            || !matches!(params.as_slice(), [Type::Int(IntTy::I32)])
            || p.types.get(expr.id as usize)? != &Type::Task
            || p.types.get(capture.id as usize)? != &Type::Int(IntTy::I32)
        { return None; }

        let plan = p.continuation(&key)?;
        let [site] = plan.sites.as_slice() else { return None };
        if !matches!(plan.slots.as_slice(), [ResumeSlot::Scalar]) || !plan.spills.is_empty()
            || plan.counted_loop.is_some() || site.pc != ResumePc::FIRST
            || site.region != ResumeRegion::ROOT || site.edge != ResumeEdge::Stop
            || site.task_slot != 0 || site.alternate_task.is_some() || site.incoming_mask != 0
            || site.outgoing_mask != 0 || site.new_spill_mask != 0 || site.writeback_mask != 0
            || plan.packed_targets() != RESUME_PRODUCED_DEADLINE || plan.packed_edges() != 0
        { return None; }

        let body = executable_body(p, worker).ok()??;
        let start = plan.deadline_start.as_ref()?;
        let delay = start.delay(body)?;
        let [producer, rest @ ..] = body.instructions.as_ref() else { return None };
        let Statement::Bind { name, init } = &producer.op else { return None };
        let make = call(p, init)?;
        if !start.prefix(body)?.is_empty() || init.id != start.producer || name != &start.binding
            || name == param || local(p, delay)? != param.as_str()
            || p.types.get(init.id as usize)? != &Type::Task
            || p.types.get(delay.id as usize)? != &Type::Int(IntTy::I32)
            || !matches!((make.target, make.arguments()),
                (CallTarget::Builtin("Task.AfterMs"), [arg]) if arg.id == delay.id)
        { return None; }
        let slice = site.instructions(body)?;
        if !std::ptr::eq(slice, rest) { return None; }
        let [wait, tail @ ..] = slice else { return None };
        let Statement::Bind { name: flag, init: await_expr } = &wait.op else { return None };
        let ExprKind::Await(inner) = &await_expr.kind else { return None };
        let Res::Compute { op } = p.resolutions.get(await_expr.id as usize)? else { return None };
        let Inputs::AwaitTaskJoin(join) = op.bind(await_expr).ok()? else { return None };
        let method = call(p, inner)?;
        if await_expr.id != site.await_id || flag == param || flag == name
            || p.types.get(await_expr.id as usize)? != &Type::Bool
            || p.types.get(join.task.id as usize)? != &Type::Task
            || local(p, join.task)? != name.as_str()
            || !matches!((method.target, method.arguments()),
                (CallTarget::BuiltinMethod { name: "Join", receiver }, []) if receiver.id == join.task.id)
        { return None; }

        for i in tail {
            match &i.op {
                Statement::Evaluate(expr) => observable(p, expr, false)?,
                Statement::Branch { condition, if_true, if_false }
                    if local(p, condition)? == flag.as_str() && p.types.get(condition.id as usize)? == &Type::Bool =>
                {
                    print_only(p, if_true)?;
                    if let Some(other) = if_false { print_only(p, other)?; }
                }
                _ => return None,
            }
        }
        Some(Self {
            key, target: target.id, capture: capture.id, producer: init.id, delay: delay.id,
            wait: await_expr.id, join: inner.id, receiver: join.task.id,
        })
    }
}

impl AotCompiler<'_> {
    pub(crate) fn case_frame_key(&self, expr: &Expr) -> Result<String, String> {
        let cases = self.packets.as_ref().and_then(|p| p.cases.as_ref())
            .filter(|c| c.linked.is_some()).ok_or("frame requires linked case domain")?;
        let proof = cases.frames.get(&expr.id).ok_or("missing case frame site")?;
        let live = FrameSite::project(self.program, expr).ok_or("unproved local deadline frame")?;
        if &live != proof { return Err("changed checked deadline frame identity".into()); }
        Ok(live.key)
    }

    pub(crate) fn emit_case_frame(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState, expr: &Expr,
    ) -> Result<Value, String> {
        self.require_builtin_module("Task", "Task.LaunchResumable")?;
        let key = self.case_frame_key(expr)?;
        let [_, capture] = self.call_plan(expr)?.arguments() else {
            return Err("missing case frame capture".into());
        };
        let ms = self.expr(builder, state, capture)?;
        if builder.func.dfg.value_type(ms) != types::I64 { return Err("invalid case frame duration".into()); }
        let id = self.resume_thunk(&key)?;
        let func = self.module.declare_func_in_func(id, builder.func);
        let entry = builder.ins().func_addr(types::I64, func);
        let register = self.hosted_import("wang_case_resume_deadline_v2", &[types::I64; 2], &[types::I64])?;
        let receipt = self.call_runtime(builder, register, &[entry, ms]).ok_or("missing case frame handle")?;
        self.require_packet_value(builder, state, receipt, "cannot register resumable Task", None)?;
        Ok(receipt)
    }
}
