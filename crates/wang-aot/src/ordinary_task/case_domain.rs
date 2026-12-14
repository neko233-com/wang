//! Private CaseV1 certificate. Only the generated self-linked test constructor
//! below can install one. W2 and the shipped compiler keep their old policy.
use super::{ordinary_wang, InvocationPlan, TaskLaunch};
use crate::{AotCompiler, Build, RuntimeId, types};
use std::collections::HashMap;
use wang_core::ast::{Expr, ExprId, ExprKind, StrSeg};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::ir::{executable_body, Call, CallTarget, Statement};
use wang_core::types::{IntTy, Type};

pub(super) struct CaseRoots {
    // A checked channel is a process-lived borrowed word, not a scalar or
    // an ownership transfer. This proof is independent of W1's raw fallback.
    borrowed: HashMap<ExprId, (String, Vec<ExprId>)>,
    imports: (RuntimeId, RuntimeId),
}

impl<'a> AotCompiler<'a> {
    pub(crate) fn case_imports(&self) -> Option<(RuntimeId, RuntimeId)> {
        self.packets.as_ref()?.cases.as_ref().map(|case| case.imports)
    }

    pub(crate) fn case_image(build: &'a Build, entries: Vec<(String, String)>) -> Result<Self, String> {
        let mut compiler = Self::configured(build, false, None, entries, false, true)?;
        let p = compiler.program;
        if compiler.test_entries != crate::select_tests(p, None)? {
            return Err("CaseV1 requires the complete ordered test selection".into());
        }
        let borrowed = checked_roots(p, &compiler.test_entries)
            .ok_or("CaseV1 cannot prove the complete native test invocation graph")?;
        let begin = compiler.hosted_import("wang_case_begin_v1", &[types::I64], &[types::I32])?;
        let run = compiler.hosted_import("wang_case_run_v1", &[types::I64; 2], &[types::I32])?;
        compiler.packets.as_mut().ok_or("CaseV1 missing packet plan")?.cases =
            Some(CaseRoots { borrowed, imports: (begin, run) });
        Ok(compiler)
    }
}

impl CaseRoots {
    pub(super) fn admits(&self, p: &CheckedProject, plan: &InvocationPlan<'_>) -> bool {
        let TaskLaunch::Ordinary(Some(target)) = &plan.launch else { return false };
        let Some((key, operands)) = self.borrowed.get(&target.id) else { return false };
        key == &plan.worker.key
            && operands.iter().copied().eq(plan.args.iter().map(|arg| arg.id))
            && plan.slots().all(|(arg, ty, _)|
                channel(ty) && p.types.get(arg.id as usize) == Some(ty))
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

// No recursion, shadowing, aliases, stores, escaping calls, detached work,
// clocks or hidden tail. A failed proof rejects this image, not just one site.
fn checked_roots(
    p: &CheckedProject,
    entries: &[(String, String)],
) -> Option<HashMap<ExprId, (String, Vec<ExprId>)>> {
    for global in p.globals_in_initialization_order() {
        if !matches!(global.ty, Type::Int(_)) { return None; }
        if let Some(expr) = &global.init {
            if !matches!(expr.kind, ExprKind::Int(_)) { sync_helper(p, expr)?; }
        }
    }
    let mut sites = HashMap::new();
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
        for inst in &executable_body(p, root).ok()??.instructions {
            let (binding, expr) = match &inst.op {
                Statement::Return(None) => continue,
                Statement::Evaluate(e) => (None, e),
                Statement::Bind { name, init } if !locals.contains_key(name.as_str()) =>
                    (Some(name.as_str()), init),
                _ => return None,
            };
            let op = call(p, expr)?;
            let ty = p.types.get(expr.id as usize)?;
            match (op.target, op.arguments()) {
                (CallTarget::Builtin("Channel.Create"), [cap])
                    if binding.is_some() && channel(ty) && matches!(cap.kind, ExprKind::Int(1..=1000000)) => {}
                (CallTarget::Builtin("Task.Launch"), [target, args @ ..]) => {
                    if p.checked_task_leaf(expr.id).is_some() || *ty != Type::Task { return None; }
                    let Res::FnRef { module, name } = p.resolutions.get(target.id as usize)? else {
                        return None;
                    };
                    let key = format!("m{module}::{name}");
                    let plan = InvocationPlan::checked(
                        p, &key, args, TaskLaunch::Ordinary(Some(target)), true,
                    ).ok()?;
                    checked_leaf(p, plan.worker)?;
                    for (arg, formal, _) in plan.slots() {
                        let binding = local(p, arg)?;
                        if locals.get(binding) != Some(&formal)
                            || p.types.get(arg.id as usize) != Some(formal) { return None; }
                    }
                    let ids = args.iter().map(|arg| arg.id).collect();
                    if sites.insert(target.id, (key, ids)).is_some() { return None; }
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
