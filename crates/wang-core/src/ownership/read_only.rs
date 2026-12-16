//! Direct checked writes through read-only input parameters.
//! The escape proof has a separate, transitive alias bit. An owned wrapper
//! need not be read-only merely because it contains a borrowed child.
use super::{borrowed, State};
use crate::ast::{Expr, ExprId, ExprKind, StrSeg};
use crate::checker::{CheckedProject, Res};
use crate::ir::{executable_body, Body, Call, CallTarget, MatchPlan, Place, Statement};
use crate::Type;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Origin {
    pub(super) here: bool,
    // Any child might carry a borrow; this slice does not distinguish siblings.
    contained: bool,
}

impl Origin {
    pub(super) const BORROW: Self = Self {
        here: true,
        contained: true,
    };

    pub(super) fn merge(&mut self, other: Self) {
        self.here |= other.here;
        self.contained |= other.contained;
    }

    fn any(self) -> bool {
        self.here || self.contained
    }

    fn projected(self) -> Self {
        Self {
            here: self.any(),
            contained: self.any(),
        }
    }
}

pub(super) fn origin(project: &CheckedProject, state: &State, expr: &Expr) -> Origin {
    let Some(ty) = project.types.get(expr.id as usize) else {
        return Origin::default();
    };
    if !borrowed::is_reference_type(project, ty) && !matches!(ty, Type::Any | Type::TypeParam) {
        return Origin::default();
    }
    let source = |e| origin(project, state, e);
    match &expr.kind {
        ExprKind::Ident(name) => state
            .binding(name)
            .map_or_else(Origin::default, |b| b.read_only),
        ExprKind::Cast { expr, .. } => source(expr),
        ExprKind::Field { base, .. } | ExprKind::Index { base, .. } => source(base).projected(),
        ExprKind::Match { arms, .. } => {
            let mut merged = Origin::default();
            for arm in arms {
                merged.merge(source(&arm.result));
            }
            merged
        }
        ExprKind::Array(items) => Origin {
            here: false,
            contained: items.iter().any(|value| source(value).any()),
        },
        ExprKind::StructLit { fields, .. } => Origin {
            here: false,
            contained: fields.iter().any(|(_, value)| source(value).any()),
        },
        ExprKind::Call { .. } => {
            let Some(call) = project
                .resolutions
                .get(expr.id as usize)
                .and_then(|res| Call::lower(expr, res))
            else {
                return Origin::default();
            };
            let CallTarget::BuiltinMethod { name, receiver } = call.target else {
                return Origin::default();
            };
            match (project.types.get(receiver.id as usize), name) {
                (Some(ty), name) if borrowed::shallow_snapshot_retains_elements(project, ty, name) => {
                    // The vector is fresh and can be changed, while reading
                    // any of its borrowed elements still projects the borrow.
                    Origin { here: false, contained: source(receiver).any() }
                }
                (Some(ty), name) if borrowed::first_retains_element(project, ty, name)
                    || borrowed::sequence_removal_retains_element(project, ty, name) =>
                {
                    source(receiver).projected()
                }
                (Some(Type::Bytes), "View") | (Some(Type::MemView), "Sub") => source(receiver),
                (Some(Type::Array(_) | Type::List(_) | Type::ReadOnlyList(_)), "Get")
                | (Some(Type::Queue(_)), "Peek")
                | (Some(Type::Map(_, _) | Type::ReadOnlyMap(_, _) | Type::Json), "Get") => {
                    source(receiver).projected()
                }
                (Some(Type::Map(_, _) | Type::ReadOnlyMap(_, _)), "GetOr") => {
                    let mut result = source(receiver).projected();
                    if let Some(default) = call.arguments().get(1) {
                        result.merge(source(default));
                    }
                    result
                }
                _ => Origin::default(),
            }
        }
        _ => Origin::default(),
    }
}

pub(super) fn mutated_base<'a>(project: &'a CheckedProject, expr: &'a Expr) -> Option<&'a Expr> {
    let call = Call::lower(expr, project.resolutions.get(expr.id as usize)?)?;
    match call.target {
        CallTarget::Simd(op) if op.memory().is_some_and(|window| window.writes) => {
            call.arguments().first()
        }
        CallTarget::BuiltinMethod { name, receiver } => {
            let ty = project.types.get(receiver.id as usize)?;
            match (ty, name) {
                (
                    Type::Array(_) | Type::List(_),
                    "Set" | "Push" | "Pop" | "Insert" | "Remove" | "Clear",
                )
                | (Type::Map(_, _), "Set" | "Remove" | "Clear")
                | (Type::Set(_), "Add" | "Remove" | "Clear")
                | (Type::Queue(_), "Push" | "Enqueue" | "Pop" | "Dequeue" | "Clear")
                | (Type::Json, "Set" | "Put" | "Push" | "Remove")
                | (Type::Bytes | Type::MemView, "Set") => Some(receiver),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The project entry and its file-imported sources. A manifest entry can
/// itself be flagged is_dep, and builtins share its package_root: neither
/// is_dep nor package_root on its own identifies an independently owned file.
fn own_source(project: &CheckedProject, id: usize) -> bool {
    let Some(module) = project.modules.get(id) else {
        return false;
    };
    let entry = &project.modules[project.entry];
    if id == project.entry {
        return true;
    }
    let path = Path::new(&module.path);
    module.package_root == entry.package_root
        && !path.starts_with("<wang-stdlib>")
        && crate::builtin_packages::lookup(&module.path).is_none()
}

type InterfaceTargets<'a> = HashMap<&'a str, HashMap<&'a str, Vec<&'a str>>>;

fn interface_targets(project: &CheckedProject) -> InterfaceTargets<'_> {
    let mut targets = InterfaceTargets::new();
    for class in project.structs.values() {
        if class.is_value || !own_source(project, class.module) {
            continue;
        }
        for identity in &class.implements {
            let Some(interface) = project.interfaces.get(identity) else { continue };
            for method in &interface.methods {
                let key = format!("{}::{}", class.key, method.name);
                let Some(implementation) = project.functions.get(&key) else { continue };
                if implementation.body.is_none() || implementation.is_extern {
                    continue;
                }
                targets.entry(interface.key.as_str()).or_default()
                    .entry(method.name.as_str()).or_default().push(implementation.key.as_str());
            }
        }
    }
    for methods in targets.values_mut() {
        for implementations in methods.values_mut() {
            implementations.sort_unstable();
            implementations.dedup();
        }
    }
    targets
}

pub(super) fn entry_functions(project: &CheckedProject) -> HashSet<String> {
    let interfaces = interface_targets(project);
    let mut pending: Vec<_> = project.main_key().into_iter().collect();
    for f in project.functions.values() {
        if own_source(project, f.module)
            && f.annotations
                .iter()
                .any(|a| matches!(a.name.as_str(), "test" | "Test"))
        {
            pending.push(f.key.clone());
        }
    }
    if pending.is_empty() {
        // A library checked on its own has no app/test execution roots.
        pending.extend(
            project
                .functions
                .values()
                .filter(|f| own_source(project, f.module))
                .map(|f| f.key.clone()),
        );
    }
    for global in project
        .globals
        .values()
        .filter(|g| own_source(project, g.module))
    {
        if let Some(expr) = &global.init {
            call_targets(project, &interfaces, expr, &mut pending);
        }
    }
    let mut reachable = HashSet::new();
    while let Some(key) = pending.pop() {
        let Some(f) = project.functions.get(&key) else {
            continue;
        };
        if !own_source(project, f.module) || !reachable.insert(key) {
            continue;
        }
        if let Ok(Some(body)) = executable_body(project, f) {
            walk(
                body,
                &mut |e| call_targets(project, &interfaces, e, &mut pending),
                &mut |_| {},
            );
        }
    }
    reachable
}

pub(super) fn store_bases(body: &Body) -> HashMap<ExprId, &Expr> {
    let mut bases = HashMap::new();
    walk(body, &mut |_| {}, &mut |store| match store.destination() {
        Place::Field { base, .. } | Place::Index { base, .. } => {
            bases.insert(store.target.id, base);
        }
        Place::Local(_) | Place::Global { .. } | Place::PackedRecord { .. } => {}
    });
    bases
}

fn walk<'a>(
    body: &'a Body,
    expr: &mut impl FnMut(&'a Expr),
    store: &mut impl FnMut(&'a crate::ir::Store),
) {
    for instr in &body.instructions {
        match &instr.op {
            Statement::Bind { init, .. } | Statement::Evaluate(init) | Statement::Spawn(init) => {
                expr(init)
            }
            Statement::PropagateResult { success, operand, .. } => {
                expr(operand);
                if success.returns() { break; }
            }
            Statement::Assign(plan) => {
                store(plan);
                for e in plan.operands() {
                    expr(e);
                }
            }
            Statement::Scope(inner) => walk(inner, expr, store),
            Statement::Branch {
                condition,
                if_true,
                if_false,
            } => {
                expr(condition);
                walk(if_true, expr, store);
                if let Some(no) = if_false {
                    walk(no, expr, store);
                }
            }
            Statement::While {
                condition, body, ..
            } => {
                expr(condition);
                walk(body, expr, store);
            }
            Statement::Range { bounds, body, .. } => {
                expr(&bounds.start);
                expr(&bounds.end);
                walk(body, expr, store);
            }
            Statement::Return(value) => {
                if let Some(value) = value {
                    expr(value);
                }
                break;
            }
            Statement::Jump(_) => break,
        }
    }
}

fn call_targets(
    project: &CheckedProject, interfaces: &InterfaceTargets<'_>, expr: &Expr, out: &mut Vec<String>,
) {
    if let Some(res) = project.resolutions.get(expr.id as usize) {
        if let Res::FnRef { module, name } = res {
            out.push(format!("m{module}::{name}"));
        }
        if let Some(plan) = Call::lower(expr, res) {
            match plan.target {
                CallTarget::Function {
                    module,
                    name,
                    is_extern: false,
                }
                | CallTarget::Extension { module, name, .. }
                | CallTarget::WriteWindow { module, writer: name } => {
                    out.push(format!("m{module}::{name}"))
                }
                CallTarget::UserMethod { key, .. } => out.push(key.to_owned()),
                CallTarget::InterfaceMethod { interface, method, receiver }
                    if matches!(project.types.get(receiver.id as usize),
                        Some(Type::Struct(key)) if key == interface) =>
                {
                    // The checked receiver has the exact interface identity.
                    // Its runtime class can be any of this nominal method set.
                    if let Some(implementations) = interfaces.get(interface).and_then(|m| m.get(method)) {
                        out.extend(implementations.iter().map(|&key| key.to_owned()));
                    }
                }
                _ => {}
            }
            for operand in plan.operands() {
                call_targets(project, interfaces, operand, out);
            }
            return;
        }
    }
    let mut visit = |e: &Expr| call_targets(project, interfaces, e, out);
    match &expr.kind {
        ExprKind::Call { callee, args } => {
            visit(callee);
            for arg in args {
                visit(arg);
            }
        }
        ExprKind::Match { .. } => {
            let plan = MatchPlan::checked(expr, &project.resolutions).expect("checked match");
            visit(plan.subject);
            for arm in plan.arms() {
                arm.pattern.visit_constants(&mut visit);
                if let Some(guard) = arm.guard {
                    visit(guard);
                }
                visit(arm.result);
            }
        }
        ExprKind::Unary { expr, .. }
        | ExprKind::Await(expr)
        | ExprKind::Cast { expr, .. }
        | ExprKind::Field { base: expr, .. } => visit(expr),
        ExprKind::Binary { left, right, .. }
        | ExprKind::Range {
            start: left,
            end: right,
        }
        | ExprKind::Index {
            base: left,
            index: right,
        } => {
            visit(left);
            visit(right);
        }
        ExprKind::Str(parts) => {
            for part in parts {
                if let StrSeg::Expr(e) = part {
                    visit(e);
                }
            }
        }
        ExprKind::Array(values) => {
            for value in values {
                visit(value);
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, value) in fields {
                visit(value);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{driver::build_sources, ir::SimdOp};

    #[test]
    fn resolved_simd_accesses_distinguish_reads_from_owned_write_destinations() {
        let source = include_str!("../../tests/support/owned_simd_windows.wang.txt");
        let project = build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect("lawful SIMD copies");
        let key = format!("m{}::copy_windows", project.entry);
        let function = project.functions.get(&key).expect("fixture helper");
        let body = executable_body(&project, function)
            .expect("checked body")
            .expect("source body");

        let mut observed = Vec::new();
        walk(
            body,
            &mut |expr| {
                let Some(Res::Simd { op }) = project.resolutions.get(expr.id as usize) else {
                    return;
                };
                let destination = mutated_base(&project, expr).map(|base| {
                    let ExprKind::Call { args, .. } = &expr.kind else {
                        panic!("checked SIMD operation is not a call");
                    };
                    assert!(std::ptr::eq(base, &args[0]));
                    let ExprKind::Ident(name) = &base.kind else {
                        panic!("fixture destination is not its owned local");
                    };
                    name.as_str()
                });
                observed.push((*op, destination));
            },
            &mut |_| {},
        );

        assert_eq!(
            observed,
            [
                (SimdOp::Load, None),
                (SimdOp::LoadFloat32, None),
                (SimdOp::LoadInt32Tail, None),
                (SimdOp::LoadFloat32Tail, None),
                (SimdOp::Store, Some("full_int_out")),
                (SimdOp::StoreFloat32, Some("full_float_out")),
                (SimdOp::StoreInt32Tail, Some("tail_int_out")),
                (SimdOp::StoreFloat32Tail, Some("tail_float_out")),
            ],
        );
        let diagnostics = super::super::check(&project);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }
}
