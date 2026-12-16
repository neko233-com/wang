//! A checked one-hop same-stack call can contain one real ordinary wait.

use super::{executable_body, CallerAwaitRoots, CheckedProject, Expr, ExprKind, FnDef, Host,
    Res, RuntimeError, Statement, Type, Value, Vm};
use crate::ast::Stmt;
use crate::ir::OrdinaryAwaitBridge;
use std::collections::HashMap;
use std::sync::Arc;

/// Certify the normal checked function body rather than interpreting an
/// approximation of it. No additional statement can access hidden roots or
/// enter another waiting frame whilst this borrowed envelope is active.
fn exact_join_bridge(project: &CheckedProject, f: &FnDef) -> Option<()> {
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
    let wait = entry.ordinary_await?.bind(init)?;
    let lexical = |expr: &Expr, name: &str, ty: &Type| {
        matches!(&expr.kind, ExprKind::Ident(actual) if actual == name)
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && project.types.get(expr.id as usize) == Some(ty)
    };
    (lexical(wait.task, parameter, &Type::Task) && lexical(value, local, &Type::Bool)).then_some(())
}

impl<H: Host> Vm<H> {
    pub(super) fn eval_await_bridge(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        await_expr: &Expr,
        bridge: OrdinaryAwaitBridge,
        evaluated: &[Value],
    ) -> Result<Value, RuntimeError> {
        let unproved = || RuntimeError::new(module, await_expr.span, "invalid checked ordinary await bridge")
            .with_code("E_VIEW_ASYNC_UNPROVEN");
        let project = self.project.clone().ok_or_else(|| unproved())?;
        let (target, name, argument, call_span) =
            bridge.bind(await_expr, &project.resolutions).ok_or_else(|| unproved())?;
        let key = format!("m{target}::{name}");
        let Some(f) = project.functions.get(&key).filter(|f| {
            f.module == target && f.name == name && exact_join_bridge(&project, f).is_some()
        }) else {
            // An ordinary same-stack await need not contain any wait at all.
            return self.eval(module, scopes, await_expr);
        };

        // A real direct call still evaluates its argument first. This may
        // change a caller alias. No root snapshots and no early view check.
        let value = self.eval(module, scopes, argument)?;
        if !self.project.as_ref().is_some_and(|active| Arc::ptr_eq(active, &project)) {
            return Err(unproved());
        }
        self.invoke_resolved_with_caller(
            f, target, vec![value], call_span, false, Some(CallerAwaitRoots { scopes, evaluated }),
        )
    }
}
