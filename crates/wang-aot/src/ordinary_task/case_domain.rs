//! Private serial native-case certificate. Only the generated self-linked test constructor
//! below can install one. W2 and the shipped compiler keep their old policy.
#[path = "case_frame.rs"]
mod frame;
use frame::FrameSite;
use super::{ordinary_wang, InvocationPlan, TaskLaunch};
use crate::{AotCompiler, Build, FnState, FunctionBuilder, InstBuilder, RuntimeId, Value, types};
use std::collections::HashMap;
use wang_core::ast::{Expr, ExprId, ExprKind, StrSeg};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::ir::{executable_body, Call, CallTarget, Statement};
use wang_core::types::{IntTy, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Root,
    With(ExprId),
    Scoped,
}

struct Site {
    key: String,
    edge: Edge,
    operands: Vec<ExprId>,
}

// Only selected direct sites: the caller's role and the exact checked
// duration expression are independent of the Task's eventual outcome.
#[derive(Clone, Copy)]
struct DeadlineSite {
    duration: ExprId,
    worker: bool,
}

struct Linked {
    consume: RuntimeId,
    child_error: RuntimeId,
}

pub(super) struct CaseRoots {
    // A checked channel is a process-lived borrowed word, not a scalar or
    // an ownership transfer. This proof is independent of W1's raw fallback.
    borrowed: HashMap<ExprId, Site>,
    deadlines: HashMap<ExprId, DeadlineSite>,
    frames: HashMap<ExprId, FrameSite>,
    linked: Option<Linked>,
    imports: (RuntimeId, RuntimeId),
}

impl<'a> AotCompiler<'a> {
    pub(crate) fn case_imports(&self) -> Option<(RuntimeId, RuntimeId)> {
        self.packets.as_ref()?.cases.as_ref().map(|case| case.imports)
    }

    pub(crate) fn case_image(build: &'a Build, entries: Vec<(String, String)>) -> Result<Self, String> {
        Self::checked_image(build, entries, false)
    }

    pub(crate) fn linked_case_image(build: &'a Build, entries: Vec<(String, String)>) -> Result<Self, String> {
        Self::checked_image(build, entries, true)
    }

    pub(crate) fn has_linked_case_image(&self) -> bool {
        self.packets.as_ref().and_then(|p| p.cases.as_ref())
            .is_some_and(|cases| cases.linked.is_some())
    }

    fn checked_image(build: &'a Build, entries: Vec<(String, String)>, linked: bool) -> Result<Self, String> {
        let mut compiler = Self::configured(build, false, None, entries, false, true)?;
        let p = compiler.program;
        if compiler.test_entries != crate::select_tests(p, None)? {
            return Err("CaseV1 requires the complete ordered test selection".into());
        }
        let mut deadlines = HashMap::new();
        let mut frames = HashMap::new();
        let borrowed = checked_roots(p, &compiler.test_entries, linked, &mut deadlines, &mut frames)
            .ok_or("CaseV1 cannot prove the complete native test invocation graph")?;
        let (begin, run, linked) = if linked {
            let consume = compiler.hosted_import("wang_case_consume_v2", &[types::I64; 3], &[types::I64])?;
            let child_error = compiler.hosted_import("wang_case_child_error_v2", &[], &[])?;
            ("wang_case_begin_v2", "wang_case_run_v2", Some(Linked { consume, child_error }))
        } else {
            ("wang_case_begin_v1", "wang_case_run_v1", None)
        };
        let begin = compiler.hosted_import(begin, &[types::I64], &[types::I32])?;
        let run = compiler.hosted_import(run, &[types::I64; 2], &[types::I32])?;
        compiler.packets.as_mut().ok_or("CaseV1 missing packet plan")?.cases =
            Some(CaseRoots { borrowed, deadlines, frames, linked, imports: (begin, run) });
        Ok(compiler)
    }

    pub(crate) fn emit_case_deadline(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState,
        expr: &Expr, args: &[Expr],
    ) -> Result<Value, String> {
        self.require_builtin_module("Task", "Task.AfterMs")?;
        let [delay] = args else { return Err("invalid checked case deadline arity".into()) };
        let (worker, on_missing) = self.case_deadline_route(expr, delay)?;
        let ms = self.expr(builder, state, delay)?;
        let role = builder.ins().iconst(types::I64, i64::from(worker));
        let schedule = self.hosted_import("wang_case_after_ms_v2", &[types::I64; 2], &[types::I64])?;
        let task = self.call_runtime(builder, schedule, &[ms, role])
            .ok_or("missing case deadline registration result")?;
        // A nonzero handle includes a real Failed receipt. Only no receipt
        // exits the current root or worker, never the surrounding process.
        self.require_packet_value(builder, state, task, "cannot register deadline Task", on_missing)?;
        if worker { self.emit_cancel_check(builder, state)?; }
        Ok(task)
    }

    pub(crate) fn case_deadline_route(
        &self, expr: &Expr, delay: &Expr,
    ) -> Result<(bool, Option<RuntimeId>), String> {
        let cases = self.packets.as_ref().and_then(|p| p.cases.as_ref())
            .ok_or("missing case domain")?;
        let image = cases.linked.as_ref().ok_or("deadline requires linked case domain")?;
        let proof = cases.deadlines.get(&expr.id).ok_or("missing case deadline proof")?;
        if proof.duration != delay.id
            || self.program.types.get(expr.id as usize) != Some(&Type::Task)
            || self.program.types.get(delay.id as usize) != Some(&Type::Int(IntTy::I32))
            || !matches!(call(self.program, expr), Some(op)
                if matches!((op.target, op.arguments()),
                    (CallTarget::Builtin("Task.AfterMs"), [arg]) if arg.id == delay.id))
        {
            return Err("case deadline site or duration mismatch".into());
        }
        Ok((proof.worker, proof.worker.then_some(image.child_error)))
    }
}

impl CaseRoots {
    // The three pieces are private consumer, disposition and worker-only
    // failure exit. A v1 certificate returns no extra transport.
    pub(super) fn route(&self, p: &CheckedProject, plan: &InvocationPlan<'_>)
        -> Result<Option<(RuntimeId, i64, Option<RuntimeId>)>, String>
    {
        let (target, edge) = match &plan.launch {
            TaskLaunch::Ordinary(Some(target)) => (*target, Edge::Root),
            TaskLaunch::CaseWith(target, tok) => (*target, Edge::With(tok.id)),
            TaskLaunch::CaseScoped(target) => (*target, Edge::Scoped),
            _ => return Err("case image forbids raw launches".into()),
        };
        let site = self.borrowed.get(&target.id).ok_or("missing checked case site")?;
        if site.key != plan.worker.key || site.edge != edge
            || site.operands.iter().copied().ne(plan.args.iter().map(|arg| arg.id))
            || !plan.slots().all(|(arg, ty, _)|
                channel(ty) && p.types.get(arg.id as usize) == Some(ty))
        {
            return Err("case packet target or binding mismatch".into());
        }
        let Some(v2) = &self.linked else { return Ok(None) };
        let code = match edge { Edge::Root => 0, Edge::With(_) => 1, Edge::Scoped => 2 };
        Ok(Some((v2.consume, code, (edge == Edge::Scoped).then_some(v2.child_error))))
    }
}

fn channel(ty: &Type) -> bool {
    matches!(ty, Type::Channel(inner) if matches!(&**inner, Type::Int(IntTy::I32 | IntTy::I64)))
}

fn call<'a>(p: &'a CheckedProject, expr: &'a Expr) -> Option<Call<'a>> {
    Call::lower(expr, p.resolutions.get(expr.id as usize)?)
}

fn text(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Str(parts)
        if parts.iter().all(|part| matches!(part, StrSeg::Text(_))))
}

fn local<'a>(p: &CheckedProject, expr: &'a Expr) -> Option<&'a str> {
    let ExprKind::Ident(name) = &expr.kind else { return None };
    matches!(p.resolutions.get(expr.id as usize)?, Res::None).then_some(name.as_str())
}

fn observable(p: &CheckedProject, expr: &Expr, root: bool) -> Option<()> {
    let op = call(p, expr)?;
    match (op.target, op.arguments()) {
        (CallTarget::Builtin("Io.Println" | "Io.Print"), [arg]) if text(arg) => Some(()),
        (CallTarget::Builtin("Panic"), [arg]) if root && text(arg) => Some(()),
        _ => None,
    }
}

// A direct, parameterless synchronous helper can fail global initialization.
// Its complete checked body is finite, cannot spawn or pass handles elsewhere.
fn sync_helper(p: &CheckedProject, expr: &Expr) -> Option<()> {
    let op = call(p, expr)?;
    let CallTarget::Function { module, name, is_extern: false } = op.target else { return None };
    let f = p.functions.get(&format!("m{module}::{name}"))?;
    if !op.arguments().is_empty() || !ordinary_wang(f) || f.is_pub || !f.params.is_empty()
        || !matches!(f.ret, Type::Int(_) | Type::Void) || f.name != name || f.module != module
    {
        return None;
    }
    for inst in &executable_body(p, f).ok()??.instructions {
        match &inst.op {
            Statement::Evaluate(e) => observable(p, e, true)?,
            Statement::Return(None) => {}
            Statement::Return(Some(v)) if matches!(v.kind, ExprKind::Int(_)) => {}
            _ => return None,
        }
    }
    Some(())
}

fn checked_leaf(p: &CheckedProject, worker: &FnDef) -> Option<()> {
    if worker.is_pub || !ordinary_wang(worker) || worker.ret != Type::Void
        || worker.params.is_empty() || worker.params.iter().any(|(_, t)| !channel(t))
    {
        return None;
    }
    for inst in &executable_body(p, worker).ok()??.instructions {
        let expr = match &inst.op {
            Statement::Return(None) => continue,
            Statement::Evaluate(e) => e,
            _ => return None,
        };
        if observable(p, expr, false).is_some() { continue; }
        let op = call(p, expr)?;
        let CallTarget::BuiltinMethod { name, receiver } = op.target else { return None };
        let binding = local(p, receiver)?;
        let ty = p.types.get(receiver.id as usize)?;
        if !worker.params.iter().any(|(param, formal)| param == binding && formal == ty) {
            return None;
        }
        match (name, op.arguments()) {
            ("Receive", []) => {}
            ("Send" | "TrySend", [v]) if matches!(v.kind, ExprKind::Int(_)) => {}
            _ => return None,
        }
    }
    Some(())
}

fn certify_site<'a>(
    p: &'a CheckedProject, sites: &mut HashMap<ExprId, Site>,
    scope: &HashMap<&str, &Type>, expr: &'a Expr, target: &'a Expr, args: &'a [Expr], edge: Edge,
) -> Option<&'a FnDef> {
    if p.checked_task_leaf(expr.id).is_some() || p.types.get(expr.id as usize)? != &Type::Task {
        return None;
    }
    let Res::FnRef { module, name } = p.resolutions.get(target.id as usize)? else { return None };
    let key = format!("m{module}::{name}");
    // Reuse W1's exact named signature check, never its raw fallback.
    let plan = InvocationPlan::checked(p, &key, args, TaskLaunch::Ordinary(Some(target)), true).ok()?;
    let f = plan.worker;
    if f.is_pub || !ordinary_wang(f) || f.ret != Type::Void || f.params.is_empty()
        || crate::is_method_key(&key) { return None; }
    for (arg, formal, _) in plan.slots() {
        if !channel(formal) || scope.get(local(p, arg)?) != Some(&formal)
            || p.types.get(arg.id as usize)? != formal { return None; }
    }
    let operands = args.iter().map(|arg| arg.id).collect();
    if sites.insert(target.id, Site { key, edge, operands }).is_some() { return None; }
    Some(f)
}

fn delay_local(ty: &Type, expr: &Expr) -> bool {
    matches!(ty, Type::Int(IntTy::I32) | Type::LitInt(_))
        && matches!(expr.kind, ExprKind::Int(value) if i32::try_from(value).is_ok())
}

fn record_deadline(
    p: &CheckedProject, deadlines: &mut HashMap<ExprId, DeadlineSite>,
    locals: &HashMap<&str, &Type>, expr: &Expr, delay: &Expr, worker: bool,
) -> Option<()> {
    if p.types.get(expr.id as usize)? != &Type::Task
        || p.types.get(delay.id as usize)? != &Type::Int(IntTy::I32) { return None; }
    match &delay.kind {
        ExprKind::Int(value) => { wang_core::ir::task_delay_ms(*value)?; }
        ExprKind::Ident(_) if matches!(locals.get(local(p, delay)?).copied()?,
            Type::Int(IntTy::I32) | Type::LitInt(_)) => {}
        _ => return None,
    }
    deadlines.insert(expr.id, DeadlineSite { duration: delay.id, worker }).is_none().then_some(())
}

fn checked_parent(
    p: &CheckedProject, parent: &FnDef, sites: &mut HashMap<ExprId, Site>,
    deadlines: &mut HashMap<ExprId, DeadlineSite>,
) -> Option<()> {
    let mut scope: HashMap<&str, &Type> =
        parent.params.iter().map(|(s, t)| (s.as_str(), t)).collect();
    let mut count = 0;
    for inst in &executable_body(p, parent).ok()??.instructions {
        let (bound, expr) = match &inst.op {
            Statement::Evaluate(e) => (None, e),
            Statement::Bind { name, init } if !scope.contains_key(name.as_str()) => (Some(name), init),
            _ => return None,
        };
        let ty = p.types.get(expr.id as usize)?;
        if let Some(name) = bound.filter(|_| delay_local(ty, expr)) {
            scope.insert(name.as_str(), ty);
            continue;
        }
        let op = call(p, expr)?;
        match (op.target, op.arguments()) {
            (CallTarget::Builtin("Task.LaunchScoped"), [target, args @ ..]) => {
                let leaf = certify_site(p, sites, &scope, expr, target, args, Edge::Scoped)?;
                checked_leaf(p, leaf)?;
            }
            (CallTarget::Builtin("Task.AfterMs"), [delay]) if bound.is_some() =>
                record_deadline(p, deadlines, &scope, expr, delay, true)?,
            _ => return None,
        }
        count += 1;
        if let Some(name) = bound { scope.insert(name.as_str(), ty); }
    }
    (1..=2).contains(&count).then_some(())
}

// No recursion, shadowing, aliases, stores, escaping calls, detached work,
// unproved clocks or hidden tail. Failed proof rejects the entire image.
fn checked_roots(
    p: &CheckedProject,
    entries: &[(String, String)],
    linked: bool,
    deadlines: &mut HashMap<ExprId, DeadlineSite>,
    frames: &mut HashMap<ExprId, FrameSite>,
) -> Option<HashMap<ExprId, Site>> {
    for global in p.globals_in_initialization_order() {
        if !matches!(global.ty, Type::Int(_)) { return None; }
        if let Some(expr) = &global.init {
            if !matches!(expr.kind, ExprKind::Int(_)) { sync_helper(p, expr)?; }
        }
    }
    let mut sites = HashMap::new();
    let mut checked = std::collections::HashSet::new();
    for (key, _) in entries {
        let root = p.functions.get(key)?;
        if !ordinary_wang(root) || root.ret != Type::Void || root.is_pub || !root.params.is_empty()
            || crate::is_method_key(key)
        {
            return None;
        }
        if p.resolutions.iter().any(|r| matches!(r, Res::Fn { module, name, .. }
            | Res::FnRef { module, name } if *module == root.module && name == &root.name)) {
            return None;
        }
        let mut locals: HashMap<&str, &Type> = HashMap::new();
        let mut started_frame = false;
        for inst in &executable_body(p, root).ok()??.instructions {
            let (binding, expr) = match &inst.op {
                Statement::Return(None) => continue,
                Statement::Evaluate(e) => (None, e),
                Statement::Bind { name, init } if !locals.contains_key(name.as_str()) =>
                    (Some(name.as_str()), init),
                _ => return None,
            };
            let ty = p.types.get(expr.id as usize)?;
            if let Some(name) = binding.filter(|_| linked && delay_local(ty, expr)) {
                locals.insert(name, ty);
                continue;
            }
            let op = call(p, expr)?;
            match (op.target, op.arguments()) {
                (CallTarget::Builtin("Task.LaunchResumable"), _) if linked && binding.is_some() && !started_frame => {
                    let proof = FrameSite::record(p, &locals, expr)?;
                    if frames.insert(expr.id, proof).is_some() { return None; }
                    started_frame = true;
                }
                (CallTarget::Builtin("Task.AfterMs"), [delay]) if linked && binding.is_some() =>
                    record_deadline(p, deadlines, &locals, expr, delay, false)?,
                (CallTarget::Builtin("Channel.Create"), [cap])
                    if binding.is_some() && channel(ty) && matches!(cap.kind, ExprKind::Int(1..=1000000)) => {}
                (CallTarget::Builtin("Cancel.Token"), [])
                    if linked && binding.is_some() && *ty == Type::Cancellation => {}
                (CallTarget::Builtin("Task.Launch" | "Task.LaunchWith"), _) => {
                    let (edge, target, args) = match (op.target, op.arguments()) {
                        (CallTarget::Builtin("Task.Launch"), [t, a @ ..]) => (Edge::Root, t, a),
                        (CallTarget::Builtin("Task.LaunchWith"), [tok, t, a @ ..]) if linked => {
                            if locals.get(local(p, tok)?).copied() != Some(&Type::Cancellation)
                                || p.types.get(tok.id as usize)? != &Type::Cancellation { return None; }
                            (Edge::With(tok.id), t, a)
                        }
                        _ => return None,
                    };
                    let f = certify_site(p, &mut sites, &locals, expr, target, args, edge)?;
                    if checked.insert(f.key.as_str()) {
                        if linked { checked_parent(p, f, &mut sites, deadlines)?; }
                        else { checked_leaf(p, f)?; }
                    }
                }
                (CallTarget::Function { .. }, _) => sync_helper(p, expr)?,
                _ if binding.is_none() => observable(p, expr, true)?,
                _ => return None,
            }
            if let Some(name) = binding { locals.insert(name, ty); }
        }
    }
    Some(sites)
}
