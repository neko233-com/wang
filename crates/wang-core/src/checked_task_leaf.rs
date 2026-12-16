//! Shared entry eligibility for checked linked and unlinked Task leaves.
//! This grammar never substitutes for the existing checked cleanup proof.
use crate::ast::{Expr, ExprKind, StrSeg};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::ir::{executable_body, AssertionInput, Body, Call, CallTarget, Division, Statement};
use crate::types::{IntTy, Type, UIntTy};
use std::collections::BTreeSet;

// One small, acyclic direct graph; never turn helper analysis into an
// unbounded compile-time walk. These are proof budgets, not runtime limits.
const MAX_DEPTH: usize = 16;
const MAX_FRAMES: usize = 64;
const MAX_NODES: usize = 4096;

pub(crate) fn check(project: &CheckedProject, worker: &FnDef) -> Option<BTreeSet<String>> {
    let mut graph = Graph {
        project,
        active: BTreeSet::new(),
        proved: BTreeSet::new(),
        remaining: MAX_NODES,
        failure_site: false,
    };
    if !graph.frame(worker, true) || !graph.failure_site {
        return None;
    }
    // Verify the ordinary graph's cleanup with the shared scoped scanner,
    // including any live worker Arc when a helper delivers failure. The
    // checked grammar, not the cleanup scanner, grants new call carriers.
    graph.proved.iter().all(|key| {
        let f = &project.functions[key];
        crate::scoped_failure::checks_leaf_cleanup(project, f, key == &worker.key, &graph.proved)
    }).then_some(graph.proved)
}

struct Graph<'a> {
    project: &'a CheckedProject,
    active: BTreeSet<String>,
    proved: BTreeSet<String>,
    remaining: usize,
    failure_site: bool,
}

impl Graph<'_> {
    fn spend(&mut self) -> bool {
        let Some(left) = self.remaining.checked_sub(1) else { return false };
        self.remaining = left;
        true
    }

    fn frame(&mut self, f: &FnDef, worker: bool) -> bool {
        if self.active.contains(&f.key) {
            return false;
        }
        if self.proved.contains(&f.key) {
            return true;
        }
        let shape = if worker {
            matches!(f.params.as_slice(), [] | [(_, Type::Bool)]) && f.ret == Type::Void
        } else {
            f.params.len() <= 4
                && f.params.iter().all(|(_, ty)| scalar_type(ty))
                && (f.ret == Type::Void || scalar_type(&f.ret))
                && f.annotations.is_empty()
        };
        if !shape || f.is_async || f.is_extern || f.is_specialization_template()
            || !f.type_params.is_empty() || f.generic_instance.is_some()
            || !f.mutable_params.is_empty() || !f.take_params.is_empty()
            || self.active.len() >= MAX_DEPTH || self.active.len() + self.proved.len() >= MAX_FRAMES
        {
            return false;
        }
        let Ok(Some(body)) = executable_body(self.project, f) else { return false };
        self.active.insert(f.key.clone());
        let ok = self.block(f, body, worker);
        self.active.remove(&f.key);
        if ok {
            self.proved.insert(f.key.clone());
        }
        ok
    }

    fn block(&mut self, f: &FnDef, body: &Body, worker: bool) -> bool {
        // Visit even unreachable source-shaped edges before a site is admitted.
        body.instructions.iter().all(|ins| self.spend() && match &ins.op {
            Statement::Bind { init, .. } => {
                self.scalar(f, init, 0)
                    || (worker && matches!(&self.project.types[init.id as usize], Type::Arc(inner) if **inner == Type::Int(IntTy::I64))
                        && matches!(builtin(self.project, init), Some(("Arc.New", [arg])) if literal_or_local(self.project, arg)))
            }
            Statement::Evaluate(expr) => self.evaluate(f, expr),
            Statement::Return(None) => f.ret == Type::Void,
            Statement::Return(Some(value)) => !worker && self.scalar(f, value, 0),
            Statement::Branch { condition, if_true, if_false } => {
                self.project.types[condition.id as usize] == Type::Bool && self.scalar(f, condition, 0)
                    && self.block(f, if_true, worker)
                    && if_false.as_ref().is_none_or(|body| self.block(f, body, worker))
            }
            Statement::Scope(body) => self.block(f, body, worker),
            _ => false,
        })
    }

    fn evaluate(&mut self, f: &FnDef, expr: &Expr) -> bool {
        let project = self.project;
        let Some(call) = Call::lower(expr, &project.resolutions[expr.id as usize]) else { return false };
        match call.assertion() {
            Ok(Some(assertion)) => {
                let concrete = match assertion.input {
                    AssertionInput::Condition(condition) => {
                        project.types[condition.id as usize] == Type::Bool
                    }
                    AssertionInput::Equality(left, right) => {
                        let left_ty = &project.types[left.id as usize];
                        let right_ty = &project.types[right.id as usize];
                        // No mixed widths/types, dynamic comparison, implicit
                        // erasure or owning temporaries enter the leaf proof.
                        left_ty == right_ty && matches!(left_ty, Type::Bool | Type::Int(_) | Type::UInt(_))
                    }
                };
                let proved = concrete && assertion.operands().all(|operand| self.scalar(f, operand, 0));
                self.failure_site |= proved;
                return proved;
            }
            Err(_) => return false,
            Ok(None) => {}
        }

        match (call.target, call.arguments()) {
            (CallTarget::Builtin("Panic"), [text]) if literal_text(text) => {
                self.failure_site = true;
                true
            }
            (CallTarget::Builtin("Io.Println" | "Io.Print"), [text]) => literal_text(text),
            _ => self.direct(f, expr, 0),
        }
    }

    fn scalar(&mut self, f: &FnDef, e: &Expr, nesting: usize) -> bool {
        let project = self.project;
        let result = &project.types[e.id as usize];
        if nesting > MAX_DEPTH || !self.spend() || !scalar_type(result) {
            return false;
        }
        if let ExprKind::Binary { op, left, right } = &e.kind {
            let unsigned = match result {
                Type::Int(IntTy::I64) => false,
                Type::UInt(UIntTy::U64) => true,
                _ => return false,
            };
            // Use the executors' shared quotient/remainder descriptor. Both
            // operand results must already have the exact same 64-bit type;
            // no inference, coercion or new conversion is issued here.
            if Division::lower(*op, unsigned).is_none()
                || &project.types[left.id as usize] != result
                || &project.types[right.id as usize] != result
            {
                return false;
            }
            let proved = self.scalar(f, left, nesting + 1) && self.scalar(f, right, nesting + 1);
            self.failure_site |= proved;
            return proved;
        }
        literal_or_local(project, e) || self.direct(f, e, nesting)
    }

    fn direct(&mut self, f: &FnDef, e: &Expr, nesting: usize) -> bool {
        let project = self.project;
        let Some(call) = Call::lower(e, &project.resolutions[e.id as usize]) else { return false };
        let CallTarget::Function { module, name, is_extern: false } = call.target else { return false };
        // Same-module, spelling-resolved ordinary free calls only. No
        // function values, extensions, alias/host callback, or FFI.
        if module != f.module || !matches!(&e.kind, ExprKind::Call { .. }) {
            return false;
        }
        let key = format!("m{module}::{name}");
        let Some(target) = project.functions.get(&key) else { return false };
        if target.module != module || target.name != name || target.key != key
            || target.params.len() != call.arguments().len()
        {
            return false;
        }
        call.arguments().iter().all(|value| self.scalar(f, value, nesting + 1)) && self.frame(target, false)
    }
}

fn scalar_type(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::LitInt(_))
}

fn literal_or_local(project: &CheckedProject, e: &Expr) -> bool {
    scalar_type(&project.types[e.id as usize])
        && match &e.kind {
            ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::WideInt(_) => true,
            ExprKind::Ident(_) => matches!(project.resolutions[e.id as usize], Res::None),
            _ => false,
        }
}


fn literal_text(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Str(parts) if parts.iter().all(|part| matches!(part, StrSeg::Text(_))))
}

fn builtin<'a>(project: &'a CheckedProject, e: &'a Expr) -> Option<(&'a str, &'a [Expr])> {
    let call = Call::lower(e, project.resolutions.get(e.id as usize)?)?;
    match call.target {
        CallTarget::Builtin(name) => Some((name, call.arguments())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checker::CheckedTaskLeafLink;

    #[test]
    fn checked_task_leaf_binds_exact_bool_operand_and_keeps_other_sites_legacy() {
        let source = r#"
            fn guarded(enabled: bool) { Assert(enabled); }
            fn numeric(enabled: int32) { Assert(false); }
            fn nullary() { Assert(false); }
            fn computed() -> bool { return true; }
            fn main() {
                let immutable: bool = false;
                var changing: bool = false;
                let number: int32 = 1;
                let direct = Task.Launch(guarded, immutable);
                let linked = Task.LaunchScoped(guarded, true);
                let legacy_mutable = Task.Launch(guarded, changing);
                let legacy_computed = Task.Launch(guarded, computed());
                let legacy_number = Task.Launch(numeric, number);
                let old = Task.Launch(nullary);
            }
        "#;
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        let main = checked.functions.get(&checked.main_key().unwrap()).unwrap();
        let body = executable_body(&checked, main).unwrap().unwrap();
        let launch = |label: &str| {
            body.instructions.iter().find_map(|instruction| match &instruction.op {
                Statement::Bind { name, init } if name == label => Some(init),
                _ => None,
            }).expect("checked fixture launch")
        };
        let direct = launch("direct");
        let direct_args = Call::lower(direct, &checked.resolutions[direct.id as usize]).unwrap().arguments();
        let linked = launch("linked");
        let linked_args = Call::lower(linked, &checked.resolutions[linked.id as usize]).unwrap().arguments();
        let old = launch("old");
        let old_args = Call::lower(old, &checked.resolutions[old.id as usize]).unwrap().arguments();
        assert_eq!(checked.checked_task_leaf_call(direct.id, "Task.Launch", direct_args),
            Some(("m0::guarded", CheckedTaskLeafLink::Unlinked)));
        assert_eq!(checked.checked_task_leaf_call(linked.id, "Task.LaunchScoped", linked_args),
            Some(("m0::guarded", CheckedTaskLeafLink::Linked)));
        assert_eq!(checked.checked_task_leaf_call(old.id, "Task.Launch", old_args),
            Some(("m0::nullary", CheckedTaskLeafLink::Unlinked)));
        assert!(checked.checked_task_leaf_call(direct.id, "Task.LaunchScoped", direct_args).is_none());
        assert!(checked.checked_task_leaf_call(direct.id, "Task.Launch", linked_args).is_none());
        // Keep the direct target exact but use another real Bool expression ID.
        let wrong_capture = [direct_args[0].clone(), linked_args[1].clone()];
        assert!(checked.checked_task_leaf_call(direct.id, "Task.Launch", &wrong_capture).is_none());
        for label in ["legacy_mutable", "legacy_computed", "legacy_number"] {
            assert!(checked.checked_task_leaf(launch(label).id).is_none());
        }
        assert!(checked.has_nullary_checked_task_leaf(CheckedTaskLeafLink::Unlinked));
        assert!(!checked.has_nullary_checked_task_leaf(CheckedTaskLeafLink::Linked));
    }

    #[test]
    fn ordinary_task_helper_graph_is_closed_and_separate_from_launch_workers() {
        let source = include_str!("../../../tests/fixtures/checked-task-helper-failure.wang");
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        let mut workers: Vec<_> = checked.checked_task_leaf_workers().collect();
        workers.sort_unstable_by_key(|&(worker, _)| worker);
        assert_eq!(workers, vec![
            ("m0::fail_with_owned_value", CheckedTaskLeafLink::Linked),
            ("m0::worker", CheckedTaskLeafLink::Unlinked),
            ("m0::worker", CheckedTaskLeafLink::Unlinked),
        ]);
        let frames: Vec<_> = checked.checked_task_leaf_frames().collect();
        assert_eq!(frames, vec![
            "m0::consume", "m0::fail_with_owned_value", "m0::gate", "m0::late_operand", "m0::worker",
        ]);
    }

    #[test]
    fn checked_task_scalar_assertions_admit_exact_comparison_and_exclude_unproved_operands() {
        let source = include_str!("../../../tests/fixtures/checked-task-scalar-assertions.wang");
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        let mut workers: Vec<_> = checked.checked_task_leaf_workers().collect();
        workers.sort_unstable_by_key(|&(worker, link)| (worker, link == CheckedTaskLeafLink::Unlinked));
        assert_eq!(workers, vec![
            ("m0::assert_eq_worker", CheckedTaskLeafLink::Unlinked),
            ("m0::assert_eq_worker", CheckedTaskLeafLink::Unlinked),
            ("m0::assert_ne_worker", CheckedTaskLeafLink::Linked),
            ("m0::assert_ne_worker", CheckedTaskLeafLink::Unlinked),
        ]);
        assert_eq!(checked.checked_task_leaf_frames().collect::<Vec<_>>(), vec![
            "m0::assert_eq_worker", "m0::assert_ne_worker", "m0::bool_left", "m0::bool_right",
            "m0::word_left", "m0::word_right",
        ]);

        let outside = r#"
            fn mixed_kind() {
                let signed: int64 = 1;
                let unsigned: uint64 = 1;
                AssertEq(signed, unsigned);
            }
            fn mixed_width() {
                let short: int32 = 1;
                let word: int64 = 1;
                AssertNe(short, word);
            }
            fn dynamic() {
                let a: any = true;
                let b: any = false;
                AssertEq(a, b);
            }
            fn floats() {
                let a: float64 = 1.0;
                let b: float64 = 2.0;
                AssertNe(a, b);
            }
            fn unknown(flag: bool) {
                let b: bool = true;
                AssertEq(flag && b, b);
            }
            fn main() {
                let a = Task.Launch(mixed_kind);
                let b = Task.Launch(mixed_width);
                let c = Task.Launch(dynamic);
                let d = Task.Launch(floats);
                let e = Task.Launch(unknown, false);
            }
        "#;
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), outside.into())])
            .unwrap();
        assert_eq!(checked.checked_task_leaf_workers().count(), 0);
        assert_eq!(checked.checked_task_leaf_frames().count(), 0);
    }

    #[test]
    fn checked_task_division_proves_exact_64_bit_trap_graph_only() {
        let source = include_str!("../../../tests/fixtures/checked-task-division-failure.wang");
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        let mut workers: Vec<_> = checked.checked_task_leaf_workers().collect();
        workers.sort_unstable_by_key(|&(worker, link)| (worker, link == CheckedTaskLeafLink::Unlinked));
        assert_eq!(workers, [
            ("m0::remainder_worker", CheckedTaskLeafLink::Linked),
            ("m0::remainder_worker", CheckedTaskLeafLink::Unlinked),
            ("m0::signed_worker", CheckedTaskLeafLink::Unlinked),
            ("m0::signed_worker", CheckedTaskLeafLink::Unlinked),
        ]);
        let frames: Vec<_> = checked.checked_task_leaf_frames().collect();
        assert!(frames.contains(&"m0::signed_division"));
        assert!(frames.contains(&"m0::unsigned_remainder"));
        assert!(!frames.contains(&"m0::remainder_parent"));

        let boundary = r#"
            fn exact() {
                let a: int64 = 16;
                let b: int64 = 3;
                let result: int64 = a / b;
            }
            fn narrow() {
                let a: int32 = 16;
                let b: int32 = 3;
                let result: int32 = a / b;
            }
            fn fractional() {
                let a: float64 = 16.0;
                let b: float64 = 3.0;
                let result: float64 = a / b;
            }
            fn addition() {
                let a: int64 = 16;
                let b: int64 = 3;
                let result: int64 = a + b;
            }
            fn conversion() {
                let a: int64 = 16;
                let b: uint64 = 3;
                let result: uint64 = (a as uint64) / b;
            }
            fn main() {
                let a = Task.Launch(exact);
                let b = Task.Launch(narrow);
                let c = Task.Launch(fractional);
                let d = Task.Launch(addition);
                let e = Task.Launch(conversion);
            }
        "#;
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), boundary.into())])
            .unwrap();
        assert_eq!(checked.checked_task_leaf_workers().collect::<Vec<_>>(),
            [("m0::exact", CheckedTaskLeafLink::Unlinked)]);
        assert_eq!(checked.checked_task_leaf_frames().collect::<Vec<_>>(), ["m0::exact"]);

        use crate::ast::BinOp;
        use crate::ir::NumericTrap;
        let signed_div = Division::lower(BinOp::Div, false).unwrap();
        let signed_rem = Division::lower(BinOp::Mod, false).unwrap();
        assert_eq!(signed_div.evaluate(i64::MIN, -1), Ok(i64::MIN));
        assert_eq!(signed_rem.evaluate(i64::MIN, -1), Ok(0));
        assert_eq!(signed_div.evaluate(16, 0), Err(NumericTrap::ZeroDivisor));
        let unsigned_rem = Division::lower(BinOp::Mod, true).unwrap();
        assert_eq!(unsigned_rem.evaluate(u64::MAX as i64, 4), Ok(3));
        assert_eq!(unsigned_rem.evaluate(u64::MAX as i64, 0), Err(NumericTrap::ZeroDivisor));
    }

    #[test]
    fn ordinary_task_helper_proof_keeps_recursive_opaque_and_owner_helpers_legacy() {
        let source = r#"
            var world: int64 = 7;

            fn cyclic() { Assert(false); cyclic(); }
            fn recurse() { cyclic(); }

            fn memo() -> int64 { return world; }
            fn reads_global() { let got = memo(); Assert(false); }

            fn allocate() {
                let seed: int64 = 1;
                let owner: Arc<int64> = Arc.New(seed);
                Assert(false);
            }
            fn owns() { allocate(); }

            fn main() {
                let cycle = Task.Launch(recurse);
                let read = Task.Launch(reads_global);
                let owner = Task.Launch(owns);
            }
        "#;
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .unwrap();
        assert_eq!(checked.checked_task_leaf_workers().count(), 0);
        assert_eq!(checked.checked_task_leaf_frames().count(), 0);
    }
}
