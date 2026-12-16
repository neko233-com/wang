//! Follow an exact checked chain of ordinary Task-to-Bool calls to a real Join.

use super::{executable_body, AwaitDelivery, CallerAwaitRoots, CheckedProject, Expr, ExprId,
    ExprKind, FnDef, Host, Res, RuntimeError, Span, Statement, Type, Value, Vm, MAX_CALL_DEPTH};
use crate::ast::Stmt;
use crate::ir::{OrdinaryAwaitBridge, OrdinaryAwaitFrame};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) struct BridgeCursor<'a> {
    project: &'a Arc<CheckedProject>,
    steps: &'a [BridgeStep<'a>],
}

struct BridgeStep<'p> {
    function: &'p FnDef,
    binding: ExprId,
    edge: Edge<'p>,
}

#[derive(Clone, Copy)]
enum Edge<'p> {
    Join(OrdinaryAwaitFrame),
    Forward { proof: OrdinaryAwaitBridge, target: usize, name: &'p str },
}

/// Certify the normal checked body. A forwarding operand may only read its
/// exact Task parameter, so there is no hidden intermediate user execution.
fn exact_bridge_step<'p>(project: &'p CheckedProject, f: &'p FnDef) -> Option<BridgeStep<'p>> {
    if !f.is_async || f.is_extern || f.ret != Type::Bool || !f.annotations.is_empty()
        || !f.type_params.is_empty() || f.is_specialization_template() || f.generic_instance.is_some()
        || !f.take_params.is_empty() || !f.mutable_params.is_empty() || project.continuation(&f.key).is_some()
    {
        return None;
    }
    let [(parameter, Type::Task)] = f.params.as_slice() else { return None };
    let [Stmt::Let { name, mutable: false, init: source, .. }, Stmt::Return { value: Some(source_tail), .. }] =
        f.body.as_ref()?.stmts.as_slice() else { return None };
    let body = executable_body(project, f).ok().flatten()?;
    let [entry, exit] = body.executable_prefix() else { return None };
    let Statement::Bind { name: local, init } = &entry.op else { return None };
    let Statement::Return(Some(value)) = &exit.op else { return None };
    if body.instructions.len() != 2 || local != name || local == parameter
        || init.id != source.id || value.id != source_tail.id
        || project.types.get(init.id as usize) != Some(&Type::Bool)
    {
        return None;
    }

    let lexical = |expr: &Expr, name: &str, ty: &Type| {
        matches!(&expr.kind, ExprKind::Ident(actual) if actual == name)
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && project.types.get(expr.id as usize) == Some(ty)
    };
    if !lexical(value, local, &Type::Bool) {
        return None;
    }

    let edge = if let Some(frame) = entry.ordinary_await {
        let wait = frame.bind(init)?;
        if !lexical(wait.task, parameter, &Type::Task) {
            return None;
        }
        Edge::Join(frame)
    } else {
        let proof = OrdinaryAwaitBridge::seal(init, &project.types, &project.resolutions)?;
        let (target, name, task, _) = proof.bind(init, &project.resolutions)?;
        if !lexical(task, parameter, &Type::Task) {
            return None;
        }
        Edge::Forward { proof, target, name }
    };
    Some(BridgeStep { function: f, binding: init.id, edge })
}

/// Resolve only exact forwarding edges, bounded by the number of real calls
/// the VM can still enter. A missing proof is not a claim of wait-freedom.
fn chain<'p>(
    project: &'p CheckedProject, mut target: usize, mut name: &'p str, remaining: usize,
) -> Option<Vec<BridgeStep<'p>>> {
    let mut seen = HashSet::new();
    let mut path = Vec::new();
    for _ in 0..remaining {
        let key = format!("m{target}::{name}");
        let f = project.functions.get(&key)?;
        if f.module != target || f.name != name || !seen.insert(f.key.as_str()) {
            return None;
        }
        let step = exact_bridge_step(project, f)?;
        let edge = step.edge;
        path.push(step);
        match edge {
            Edge::Join(_) => return Some(path),
            Edge::Forward { target: module, name: next, .. } => {
                target = module;
                name = next;
            }
        }
    }
    None
}

fn invalid(module: usize, span: Span) -> RuntimeError {
    RuntimeError::new(module, span, "invalid checked ordinary await bridge")
        .with_code("E_VIEW_ASYNC_UNPROVEN")
}

impl<H: Host> Vm<H> {
    fn current_bridge_project(&self, expected: &Arc<CheckedProject>) -> bool {
        self.project.as_ref().is_some_and(|active| Arc::ptr_eq(active, expected))
            && matches!(self.await_delivery, AwaitDelivery::Ordinary)
    }

    pub(super) fn eval_await_bridge(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        await_expr: &Expr,
        bridge: OrdinaryAwaitBridge,
        evaluated: &[Value],
    ) -> Result<Value, RuntimeError> {
        let unproved = || invalid(module, await_expr.span);
        let project = self.project.clone().ok_or_else(|| unproved())?;
        let (target, name, argument, call_span) =
            bridge.bind(await_expr, &project.resolutions).ok_or_else(|| unproved())?;
        let Some(steps) = chain(&project, target, name, MAX_CALL_DEPTH.saturating_sub(self.call_depth)) else {
            // Pure, cyclic and other unproved same-stack paths keep their
            // ordinary evaluator and existing call-depth behavior.
            return self.eval(module, scopes, await_expr);
        };
        let first = steps.first().ok_or_else(|| unproved())?;

        // This may mutate a caller alias. No snapshot and no early admission.
        let value = self.eval(module, scopes, argument)?;
        if !self.current_bridge_project(&project) {
            return Err(unproved());
        }
        self.invoke_resolved_with_caller(first.function, target, vec![value], call_span, false,
            Some(CallerAwaitRoots {
                scopes, evaluated, previous: None, cursor: BridgeCursor { project: &project, steps: &steps },
            }))
    }

    pub(super) fn eval_inherited_await(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        init: &Expr,
        caller: CallerAwaitRoots<'_>,
    ) -> Result<Value, RuntimeError> {
        let unproved = || invalid(module, init.span);
        let BridgeCursor { project, steps } = caller.cursor;
        let (step, suffix) = steps.split_first().ok_or_else(|| unproved())?;
        if step.binding != init.id || step.function.module != module || !self.current_bridge_project(project) {
            return Err(unproved());
        }
        match step.edge {
            Edge::Join(frame) => {
                if !suffix.is_empty() {
                    return Err(unproved());
                }
                self.wait_checked_frame(module, scopes, init, frame, &[], Some(caller), None)
            }
            Edge::Forward { proof, target, name } => {
                let next = suffix.first().ok_or_else(|| unproved())?;
                let (resolved, resolved_name, argument, span) =
                    proof.bind(init, &project.resolutions).ok_or_else(|| unproved())?;
                if resolved != target || resolved_name != name || next.function.module != target
                    || next.function.name != name
                {
                    return Err(unproved());
                }
                let value = self.eval(module, scopes, argument)?;
                if !self.current_bridge_project(project) {
                    return Err(unproved());
                }
                self.invoke_resolved_with_caller(next.function, target, vec![value], span, false,
                    Some(CallerAwaitRoots {
                        scopes, evaluated: &[], previous: Some(&caller),
                        cursor: BridgeCursor { project, steps: suffix },
                    }))
            }
        }
    }
}
