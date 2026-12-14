//! Eligibility only, not a second Task lowering. The caller supplies selected
//! native-test entries; ordinary compilation has no packet roots.
use super::{ordinary_wang, CaptureOwner, InvocationPlan, TaskLaunch};
use std::collections::{HashMap, HashSet};
use wang_core::ast::{Expr, ExprId, ExprKind, StrSeg};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::ir::{executable_body, Call, CallTarget, Statement};
use wang_core::types::{IntTy, Type};

pub(crate) struct PacketRoots {
    // Keyed by the worker reference at the site, not the worker's name.
    operands: HashMap<ExprId, Vec<ExprId>>,
}

impl PacketRoots {
    pub(crate) fn checked(project: &CheckedProject, entries: &[(String, String)]) -> Result<Self, String> {
        if entries.is_empty() {
            return Err("packet roots require selected native tests".into());
        }
        let valid: HashSet<_> = crate::select_tests(project, None)?.into_iter().collect();
        if entries.iter().any(|entry| !valid.contains(entry)) {
            return Err("packet roots require checked test identities".into());
        }
        let referenced: HashSet<_> = project.resolutions.iter().filter_map(|res| match res {
            Res::Fn { module, name, .. } | Res::FnRef { module, name }
            | Res::Extension { module, name } | Res::ReadWindow { module, reader: name } => {
                Some((*module, name.as_str()))
            }
            _ => None,
        }).collect();
        let mut roots = Self { operands: HashMap::new() };
        for global in project.globals_in_initialization_order() {
            if let Some(init) = &global.init {
                roots.note(project, init)?;
            }
        }
        for (key, _) in entries {
            let f = project.functions.get(key).ok_or("missing selected native test")?;
            if !ordinary_wang(f) || f.is_pub || !f.params.is_empty() || f.ret != Type::Void
                || crate::is_method_key(key) || referenced.contains(&(f.module, f.name.as_str()))
            {
                continue;
            }
            let body = executable_body(project, f).map_err(|e| e.to_string())?
                .ok_or("missing selected native test body")?;
            for instruction in body.executable_prefix() {
                if let Statement::Bind { init: expr, .. } | Statement::Evaluate(expr) = &instruction.op {
                    roots.note(project, expr)?;
                }
            }
        }
        Ok(roots)
    }

    fn note(&mut self, project: &CheckedProject, expr: &Expr) -> Result<(), String> {
        let Some(call) = project.resolutions.get(expr.id as usize)
            .and_then(|res| Call::lower(expr, res)) else { return Ok(()) };
        if !matches!(call.target, CallTarget::Builtin("Task.Launch")) {
            return Ok(());
        }
        let Some((target, args)) = call.arguments().split_first() else {
            return Err("missing ordinary task target".into());
        };
        let ids = args.iter().map(|arg| arg.id).collect();
        if self.operands.insert(target.id, ids).is_some() {
            return Err("duplicate ordinary task site".into());
        }
        Ok(())
    }

    pub(crate) fn admits(&self, project: &CheckedProject, plan: &InvocationPlan<'_>) -> bool {
        let TaskLaunch::Ordinary(Some(target)) = &plan.launch else { return false };
        let Some(ids) = self.operands.get(&target.id) else { return false };
        ids.iter().copied().eq(plan.args.iter().map(|arg| arg.id))
            && plan.owners.is_some()
            && plan.slots().all(|(_, _, owner)| matches!(owner,
                Some(CaptureOwner::Scalar | CaptureOwner::RetainArc | CaptureOwner::MoveArcNew)))
            && is_leaf(project, plan.worker)
    }
}

// A normal return or a simple observation only. In particular no user calls,
// worker assertions, child launches, blocking, hidden dead tails or globals.
fn is_leaf(project: &CheckedProject, worker: &FnDef) -> bool {
    let Ok(Some(body)) = executable_body(project, worker) else { return false };
    body.instructions.iter().all(|instruction| match &instruction.op {
        Statement::Return(None) => true,
        Statement::Bind { init, .. } => scalar(project, init),
        Statement::Evaluate(expr) => {
            let Some(call) = project.resolutions.get(expr.id as usize)
                .and_then(|res| Call::lower(expr, res)) else { return false };
            matches!((call.target, call.arguments()),
                (CallTarget::Builtin("Io.Print" | "Io.Println"), [arg])
                    if scalar(project, arg) || matches!(&arg.kind, ExprKind::Str(parts)
                        if parts.iter().all(|part| matches!(part, StrSeg::Text(_)))))
        }
        _ => false,
    })
}

fn scalar(project: &CheckedProject, expr: &Expr) -> bool {
    let Some(ty) = project.types.get(expr.id as usize) else { return false };
    let Some(res) = project.resolutions.get(expr.id as usize) else { return false };
    if !matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::LitInt(_)) {
        return false;
    }
    match &expr.kind {
        ExprKind::Ident(_) => matches!(res, Res::None),
        ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) => true,
        ExprKind::Call { .. } => {
            let Some(call) = Call::lower(expr, res) else { return false };
            matches!(call.target, CallTarget::BuiltinMethod { name: "Get", receiver }
                if call.arguments().is_empty()
                && matches!(receiver.kind, ExprKind::Ident(_))
                && matches!(project.resolutions.get(receiver.id as usize), Some(Res::None))
                && matches!(project.types.get(receiver.id as usize), Some(Type::Arc(t)) if **t == Type::Int(IntTy::I64))
                && ty == &Type::Int(IntTy::I64))
        }
        _ => false,
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests {
    use super::*;
    use crate::tests::in_memory_build;

    fn binding<'a>(project: &'a CheckedProject, caller: &str, label: &str) -> &'a Expr {
        let caller = &project.functions[&format!("m{}::{caller}", project.entry)];
        executable_body(project, caller).unwrap().unwrap().instructions.iter()
            .find_map(|instruction| match &instruction.op {
                Statement::Bind { name, init } if name == label => Some(init),
                _ => None,
            }).unwrap()
    }

    fn split<'a>(project: &CheckedProject, expr: &'a Expr) -> (&'a Expr, &'a [Expr], String) {
        let ExprKind::Call { args, .. } = &expr.kind else { panic!("expected a launch") };
        let (target, args) = args.split_first().unwrap();
        let Res::FnRef { module, name } = &project.resolutions[target.id as usize] else {
            panic!("expected a worker");
        };
        (target, args, format!("m{module}::{name}"))
    }

    fn accepted(project: &CheckedProject, roots: &PacketRoots, expr: &Expr) -> bool {
        let (target, args, key) = split(project, expr);
        let plan = InvocationPlan::checked(
            project, &key, args, TaskLaunch::Ordinary(Some(target)), true,
        ).unwrap();
        roots.admits(project, &plan)
    }

    #[test]
    fn packet_site_requires_real_root_and_all_owned_or_scalar_slots() {
        let build = in_memory_build(r#"
            fn empty() {}
            fn observe(a: Arc<int64>, b: Arc<int64>, c: Arc<int64>, n: int64) {
                Io.Println(a.Get());
                Io.Println(n);
            }
            fn produce() -> Arc<int64> { return Arc.New(8); }
            let initial: Task = Task.Launch(empty);
            @test fn example() {
                let s: Arc<int64> = Arc.New(7);
                let n: int64 = 9;
                let yes = Task.Launch(observe, s, s, Arc.New(8 as int64), n);
                let produced = Task.Launch(observe, s, s, produce(), n);
                let cloned = Task.Launch(observe, s, s, s.Clone(), n);
                let width = Task.Launch(observe, s, s, s, 9);
            }
        "#);
        let p = &build.program;
        let entries = crate::select_tests(p, None).unwrap();
        assert!(PacketRoots::checked(p, &[]).is_err());
        assert!(PacketRoots::checked(p, &[(format!("m{}::empty", p.entry), "empty".into())]).is_err());
        let roots = PacketRoots::checked(p, &entries).unwrap();
        let initial = p.globals_in_initialization_order().find_map(|g| g.init.as_ref()).unwrap();
        assert!(accepted(p, &roots, initial));
        let yes = binding(p, "example", "yes");
        assert!(accepted(p, &roots, yes));
        for label in ["produced", "cloned", "width"] {
            assert!(!accepted(p, &roots, binding(p, "example", label)), "{label}");
        }
        let (target, args, key) = split(p, yes);
        let mut reordered = args.to_vec();
        reordered.swap(0, 1);
        let swapped = InvocationPlan::checked(
            p, &key, &reordered, TaskLaunch::Ordinary(Some(target)), true,
        ).unwrap();
        assert!(!roots.admits(p, &swapped));
        for launch in [TaskLaunch::Ordinary(None), TaskLaunch::Detached, TaskLaunch::Scoped,
                       TaskLaunch::Fallible, TaskLaunch::CheckedLeaf] {
            let plan = InvocationPlan::checked(p, &key, args, launch, true).unwrap();
            assert!(!roots.admits(p, &plan));
        }
    }

    #[test]
    fn packet_site_does_not_extend_to_helpers_referenced_tests_or_non_leaf_workers() {
        let build = in_memory_build(r#"
            fn plain() {}
            fn helper() { let nested = Task.Launch(plain); }
            fn writer(out: Channel<int>) { out.TrySend(1); }
            fn may_fail(value: int64) { Assert(value != 0); }
            @test fn indirect() { let also = Task.Launch(plain); }
            @test fn direct() {
                indirect();
                let ch: Channel<int> = Channel.Create(1);
                let n: int64 = 2;
                let simple = Task.Launch(plain);
                let transitive = Task.Launch(helper);
                let channel = Task.Launch(writer, ch);
                let failure = Task.Launch(may_fail, n);
            }
        "#);
        let p = &build.program;
        let roots = PacketRoots::checked(p, &crate::select_tests(p, None).unwrap()).unwrap();
        assert!(accepted(p, &roots, binding(p, "direct", "simple")));
        for (caller, name) in [("indirect", "also"), ("helper", "nested"),
                               ("direct", "channel"), ("direct", "transitive"),
                               ("direct", "failure")] {
            assert!(!accepted(p, &roots, binding(p, caller, name)), "{caller}::{name}");
        }
    }
}
