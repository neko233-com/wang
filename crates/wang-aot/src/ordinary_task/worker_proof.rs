//! Pre-emission source proof only. No runtime permission and no spawn selection.
//! The private accepted/declined image proved ordered capture return for its
//! observation worker, not this worker subset, thread exit, or default safety.
//! A future consumer must still bind the same site/function to its emitted CLIF,
//! complete reachable callee closure and exact runtime ABI before choosing a route.

use super::{StageAction, StagedInvocation};
use wang_core::ast::{BinOp, Block, Expr, ExprId, ExprKind, Stmt, UnOp};
use wang_core::checker::{CheckedProject, Res};
use wang_core::ir::{executable_body, Body, Statement};
use wang_core::types::{IntTy, Type};

const MAX_NODES: usize = 24;
const MAX_EXPR_DEPTH: usize = 4;

struct WorkerCandidate<'a> {
    site: ExprId,
    staged: StagedInvocation<'a>,
    body: &'a Body,
}

fn candidate(
    project: &CheckedProject,
    site: ExprId,
    win64_msvc: bool,
) -> Result<Option<WorkerCandidate<'_>>, String> {
    let Some(staged) = StagedInvocation::for_entry_site(project, site, win64_msvc)? else {
        return Ok(None);
    };
    // v1 is one exact callback signature and argument order, not any two
    // machine-word captures. The staged plan checked the named worker,
    // actual/formal types, and immutable lexical origin of the retained Arc.
    let slots = staged.slots().map(|s| (s.context_offset, s.action));
    if !slots.eq([(8, StageAction::CopyI64), (16, StageAction::RetainArcI64)]) {
        return Ok(None);
    }
    let worker = staged.worker;
    if worker.module != project.entry
        || worker.key != format!("m{}::{}", project.entry, worker.name)
        || !worker.annotations.is_empty()
        || worker.dll.is_some()
    {
        return Ok(None);
    }
    let [(signed_name, Type::Int(IntTy::I64)), (arc_name, Type::Arc(inner))] =
        worker.params.as_slice()
    else {
        return Ok(None);
    };
    if signed_name == arc_name || **inner != Type::Int(IntTy::I64) {
        return Ok(None);
    }
    let Some(source) = worker.body.as_ref() else { return Ok(None); };
    let Some(body) = executable_body(project, worker).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let mut verifier = Verifier { project, remaining: MAX_NODES, used_branch: false };
    // In this tier the Arc is an opaque capture kept alive by the future
    // callback. It cannot be read, rebound, copied or dereferenced by the body.
    let bindings = vec![(signed_name.as_str(), Scalar::I64), (arc_name.as_str(), Scalar::OpaqueArc)];
    Ok(verifier.region(source, body, bindings, false).then_some(WorkerCandidate { site, staged, body }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    I64,
    Bool,
    OpaqueArc,
}

type Bindings<'a> = Vec<(&'a str, Scalar)>;

struct Verifier<'a> {
    project: &'a CheckedProject,
    remaining: usize,
    used_branch: bool,
}

impl Verifier<'_> {
    fn charge(&mut self) -> bool {
        let Some(next) = self.remaining.checked_sub(1) else { return false; };
        self.remaining = next;
        true
    }

    fn region<'source>(
        &mut self,
        source: &'source Block,
        body: &Body,
        mut bindings: Bindings<'source>,
        within_branch: bool,
    ) -> bool {
        // Inspect both arms and every checked statement; do not borrow the
        // executable-prefix shortcut to hide unsupported unreachable tails.
        if source.stmts.len() != body.instructions.len()
            || body.executable_prefix().len() != body.instructions.len()
        {
            return false;
        }
        for (source_stmt, ir) in source.stmts.iter().zip(body.instructions.iter()) {
            if !self.charge() { return false; }
            match (source_stmt, &ir.op) {
                (Stmt::Let { name, mutable: false, init, .. },
                 Statement::Bind { name: checked_name, init: checked })
                    if name == checked_name && init.id == checked.id =>
                {
                    // v1 forbids even well-typed lexical shadowing. Children
                    // receive copies of the lexical slots, not each other's locals.
                    if bindings.iter().any(|(bound, _)| *bound == name.as_str()) {
                        return false;
                    }
                    let Some(ty) = self.expression(checked, &bindings, 0) else { return false; };
                    bindings.push((name.as_str(), ty));
                }
                (Stmt::If { cond, then_block, else_block, .. },
                 Statement::Branch { condition, if_true, if_false })
                    if !within_branch && !self.used_branch && cond.id == condition.id =>
                {
                    self.used_branch = true;
                    if self.expression(condition, &bindings, 0) != Some(Scalar::Bool)
                        || !self.region(then_block, if_true, bindings.clone(), true)
                    {
                        return false;
                    }
                    match (else_block, if_false) {
                        (None, None) => {}
                        (Some(source_arm), Some(checked_arm))
                            if self.region(source_arm, checked_arm, bindings.clone(), true) => {}
                        _ => return false,
                    }
                }
                (Stmt::Return { value: None, .. }, Statement::Return(None)) => {}
                // Calls (including intrinsics), stores, loops, await/spawn,
                // propagation, arbitrary blocks, etc. have no v1 proof.
                _ => return false,
            }
        }
        true
    }

    fn expression(&mut self, e: &Expr, bindings: &[(&str, Scalar)], depth: usize) -> Option<Scalar> {
        if depth > MAX_EXPR_DEPTH || !self.charge()
            || !matches!(self.project.resolutions.get(e.id as usize), Some(Res::None))
        {
            return None;
        }
        let actual = match self.project.types.get(e.id as usize)? {
            Type::Int(IntTy::I64) => Scalar::I64,
            Type::Bool => Scalar::Bool,
            _ => return None,
        };
        let expected = match &e.kind {
            ExprKind::Int(_) => Scalar::I64,
            ExprKind::Bool(_) => Scalar::Bool,
            ExprKind::Ident(name) => bindings.iter().find(|(n, _)| *n == name.as_str())?.1,
            ExprKind::Unary { op: UnOp::Not, expr }
                if self.expression(expr, bindings, depth + 1) == Some(Scalar::Bool) => Scalar::Bool,
            ExprKind::Binary { op, left, right }
                if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
                    && self.expression(left, bindings, depth + 1) == Some(Scalar::I64)
                    && self.expression(right, bindings, depth + 1) == Some(Scalar::I64) => Scalar::Bool,
            // No arithmetic in the initial subset, including division and
            // remainder; no memory operands or hidden helper calls either.
            _ => return None,
        };
        (actual == expected).then_some(actual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wang_core::driver::build_sources;

    fn checked_source(worker: &str, launch: &str) -> String {
        format!(r#"
            fn worker(n: int64, owner: Arc<int64>) {{ {worker} }}
            fn report(n: int64) {{ Io.Println(n); }}
            fn main() {{
                let signed: int64 = -5000000003;
                let owner: Arc<int64> = Arc.New(0 as int64);
                var replaceable: Arc<int64> = Arc.New(1 as int64);
                let job = {launch};
                job.Join();
            }}
        "#)
    }

    fn checked(source: &str) -> (std::sync::Arc<CheckedProject>, ExprId) {
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
        let main = &project.functions[&format!("m{}::main", project.entry)];
        let site = executable_body(&project, main).unwrap().unwrap()
            .executable_prefix().iter().find_map(|ins| match &ins.op {
                Statement::Bind { name, init } if name == "job" => Some(init.id),
                _ => None,
            }).expect("existing checked bound launch");
        (project, site)
    }

    #[test]
    fn accepts_exact_staging_and_bounded_worker_on_both_arms() {
        for worker in [
            "let copy: int64 = n;",
            r#"
                let pivot: int64 = 7;
                let positive: bool = n > pivot;
                if (!positive) { let saved: int64 = n; return; }
                else { let saved: int64 = pivot; }
            "#,
        ] {
            let (p, site) = checked(&checked_source(worker, "Task.Launch(worker, signed, owner)"));
            let admitted = candidate(&p, site, true).unwrap().expect(worker);
            assert_eq!(admitted.site, site);
            let def = &p.functions[&format!("m{}::worker", p.entry)];
            assert!(std::ptr::eq(admitted.staged.worker, def));
            assert!(std::ptr::eq(admitted.body, executable_body(&p, def).unwrap().unwrap()));
            assert_eq!(admitted.staged.rollback(2).unwrap().map(|s| s.context_offset).collect::<Vec<_>>(), vec![16]);
            assert!(candidate(&p, site, false).unwrap().is_none());
        }
    }

    #[test]
    fn denies_execution_graphs_the_capture_descriptor_alone_accepts() {
        for worker in [
            "Io.Println(n);",
            "report(n);",
            "worker(n, owner);",
            "let two: int64 = 2; let half: int64 = n / two;",
            "let another: Arc<int64> = Arc.New(n);",
            "let copied: Arc<int64> = owner;",
            "let child = Task.Launch(report, n); child.Join();",
            "while (false) { Io.Println(n); }",
            "if (true) { let copy: int64 = n; } else { Io.Println(n); }",
            "if (true) { if (false) { return; } }",
            "if (true) {} if (false) {}",
            "var local: int64 = n;",
        ] {
            let (p, site) = checked(&checked_source(worker, "Task.Launch(worker, signed, owner)"));
            assert!(StagedInvocation::for_entry_site(&p, site, true).unwrap().is_some(), "{worker}");
            assert!(candidate(&p, site, true).unwrap().is_none(), "{worker}");
        }
    }

    #[test]
    fn denies_unproved_origins_target_identity_and_budget() {
        for launch in [
            "Task.Launch(worker, signed, replaceable)",
            "Task.Launch(worker, signed, Arc.New(signed))",
            "Task.LaunchScoped(worker, signed, owner)",
        ] {
            let (p, site) = checked(&checked_source("", launch));
            assert!(candidate(&p, site, true).unwrap().is_none(), "{launch}");
        }
        let worker = (0..MAX_NODES).map(|i| format!("let local{i}: int64 = n; "))
            .collect::<Vec<_>>().join("");
        let (p, site) = checked(&checked_source(&worker, "Task.Launch(worker, signed, owner)"));
        assert!(candidate(&p, site, true).unwrap().is_none());

        let (mut p, site) = checked(&checked_source("", "Task.Launch(worker, signed, owner)"));
        let key = format!("m{}::worker", p.entry);
        let mut wrong_nominal = p.functions[&key].clone();
        wrong_nominal.key = format!("m{}::other", p.entry);
        std::sync::Arc::get_mut(&mut p).unwrap().functions.insert(key, wrong_nominal);
        assert!(candidate(&p, site, true).is_err());
    }
}
