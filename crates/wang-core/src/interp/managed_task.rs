//! Closed ordinary VM Task carrier certificate and exact checked launch bridge.
use super::*;
use crate::builtins::managed_task::Scope;
use std::collections::HashSet;

#[derive(Clone)]
enum Capture {
    Task,
    ScalarChannel,
}

#[derive(Clone)]
struct Site {
    worker: String,
    target: ExprId,
    captures: Vec<(ExprId, Capture)>,
}

pub(super) struct Plan {
    project: std::sync::Weak<CheckedProject>,
    entry: String,
    sites: HashMap<ExprId, Site>,
}

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::LitInt(_))
}

fn scalar_channel(ty: &Type) -> bool {
    matches!(ty, Type::Channel(item) if matches!(&**item, Type::Bool | Type::Int(crate::types::IntTy::I64)))
}

fn allowed_annotation(ty: &TypeRef) -> bool {
    let TypeRefKind::Named { module: None, name, args } = &ty.kind else { return false };
    match name.as_str() {
        "Task" | "bool" | "int32" | "int64" => args.is_empty(),
        "Channel" => matches!(args.as_slice(), [TypeRef {
            kind: TypeRefKind::Named { module: None, name, args }, ..
        }] if matches!(name.as_str(), "bool" | "int64") && args.is_empty()),
        _ => false,
    }
}

fn local(project: &CheckedProject, expression: &Expr, locals: &HashSet<String>) -> bool {
    matches!(&expression.kind, ExprKind::Ident(name) if locals.contains(name))
        && matches!(project.resolutions.get(expression.id as usize), Some(Res::None))
}

impl Plan {
    pub(super) fn prove(project: &Arc<CheckedProject>) -> Option<Self> {
        let [module] = project.modules.as_slice() else { return None };
        if project.entry != module.id || module.is_dep || !module.aliases.is_empty() ||
            !module.package_imports.is_empty() || !project.globals.is_empty() ||
            !project.structs.is_empty() || !project.interfaces.is_empty() || !project.enums.is_empty()
            || project.uses_typed_tasks() || project.uses_resumable_tasks()
        {
            return None;
        }
        let main = Vm::<crate::host::StdHost>::run_entry(project).ok()?;
        let mut plan = Self {
            project: Arc::downgrade(project), entry: main.key.clone(), sites: HashMap::new(),
        };
        if !main.params.is_empty() || project.functions.len() > 5 {
            return None;
        }
        for function in project.functions.values() {
            let root = function.key == main.key;
            if function.module != module.id || function.is_async || function.is_extern ||
                function.is_pub || function.generic_instance.is_some() || !function.type_params.is_empty() ||
                !function.take_params.is_empty() || !function.mutable_params.is_empty() ||
                !function.annotations.is_empty() || function.ret != Type::Void ||
                function.params.iter().any(|(_, ty)| !scalar_channel(ty) && *ty != Type::Task)
            {
                return None;
            }
            let body = crate::ir::executable_body(project, function).ok().flatten()?;
            let mut names = function.params.iter().map(|(name, _)| name.to_owned()).collect::<HashSet<_>>();
            let mut remaining: usize = 48;
            if !plan.body(project, body, function.body.as_ref()?, &mut names, root, 0, &mut remaining) {
                return None;
            }
        }
        (!plan.sites.is_empty() && plan.sites.len() <= 8).then_some(plan)
    }

    pub(super) fn matches(&self, project: &Arc<CheckedProject>, entry: &FnDef) -> bool {
        self.project.as_ptr() == Arc::as_ptr(project) && self.entry == entry.key
    }

    fn body(
        &mut self, project: &CheckedProject, body: &Body, written: &crate::ast::Block, names: &mut HashSet<String>,
        root: bool, depth: u8, remaining: &mut usize,
    ) -> bool {
        if depth > 4 || body.instructions.len() != written.stmts.len() { return false; }
        for (instruction, syntax) in body.instructions.iter().zip(&written.stmts) {
            let Some(left) = remaining.checked_sub(1) else { return false };
            *remaining = left;
            match (&instruction.op, syntax) {
                (Statement::Bind { name, init },
                 Stmt::Let { name: local, mutable: false, ty, init: authored, .. })
                    if name == local && init.id == authored.id =>
                {
                    if !ty.as_ref().is_none_or(allowed_annotation)
                        || !self.expression(project, init, names, root, true)
                        || !names.insert(name.clone())
                    {
                        return false;
                    }
                }
                (Statement::Evaluate(expr), Stmt::Expr(authored)) if expr.id == authored.id &&
                    self.expression(project, expr, names, root, true) => {}
                (Statement::Scope(child), Stmt::Block(syntax)) => {
                    if !self.body(project, child, syntax, &mut names.clone(), root, depth + 1, remaining) {
                        return false;
                    }
                }
                (Statement::Return(None), Stmt::Return { value: None, .. }) => {}
                _ => return false,
            }
        }
        true
    }

    fn expression(        &mut self, project: &CheckedProject, expr: &Expr, names: &HashSet<String>,
        root: bool, allow_new_task: bool,
    ) -> bool {
        let Some(ty) = project.types.get(expr.id as usize) else { return false };
        // A checked Channel.Create may still have its unparameterized
        // constructor result; only that exact builtin may use the placeholder.
        let channel_constructor = matches!(ty, Type::Channel(item) if **item == Type::Error)
            && matches!(project.resolutions.get(expr.id as usize),
                Some(Res::Builtin { name }) if name == "Channel.Create");
        if !channel_constructor && !scalar(ty) && !scalar_channel(ty)
            && !matches!(ty, Type::Task | Type::Void)
        {
            return false;
        }
        if matches!(expr.kind, ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Bool(_)) {
            return scalar(ty);
        }
        if local(project, expr, names) {
            return scalar(ty) || scalar_channel(ty) || *ty == Type::Task;
        }
        let Some(call) = project.resolutions.get(expr.id as usize).and_then(|res| Call::lower(expr, res))
            else { return false };
        let args = call.arguments();
        let scalar_arg = |arg: &Expr| project.types.get(arg.id as usize).is_some_and(scalar);
        match call.target {
            CallTarget::Builtin("Task.Launch") => {
                if !root || !allow_new_task || *ty != Type::Task {
                    return false;
                }
                let Some((target, arguments)) = args.split_first() else { return false };
                let Some(Res::FnRef { module, name }) = project.resolutions.get(target.id as usize)
                    else { return false };
                if !matches!(target.kind, ExprKind::Ident(_)) || *module != project.entry || name == "main" {
                    return false;
                }
                let worker = format!("m{module}::{name}");
                let Some(function) = project.functions.get(&worker) else { return false };
                if function.params.len() != arguments.len() || arguments.len() > 4 {
                    return false;
                }
                let captures: Option<Vec<_>> = arguments.iter().zip(&function.params).map(|(arg, (_, required))| {
                    if !local(project, arg, names) || project.types.get(arg.id as usize) != Some(required) {
                        return None;
                    }
                    let carrier = if *required == Type::Task { Capture::Task }
                        else if scalar_channel(required) { Capture::ScalarChannel }
                        else { return None };
                    Some((arg.id, carrier))
                }).collect();
                let Some(captures) = captures else { return false };
                self.sites.insert(expr.id, Site { worker, target: target.id, captures }).is_none()
            }
            CallTarget::Builtin("Channel.Create") => root && (scalar_channel(ty) || channel_constructor) &&
                args.len() == 1 && matches!(&args[0].kind, ExprKind::Int(n) if (1..=8).contains(n)),
            CallTarget::Builtin("Assert" | "AssertEq") => args.iter().all(|arg| {
                scalar_arg(arg) && self.expression(project, arg, names, root, false)
            }),
            CallTarget::BuiltinMethod { name, receiver } => {
                if !local(project, receiver, names) {
                    return false;
                }
                match project.types.get(receiver.id as usize) {
                    Some(Type::Task) => args.is_empty() && *ty == Type::Bool &&
                        (matches!(name, "IsDone" | "IsCompleted" | "IsCancelled" | "IsFailed" | "Cancel")
                        || (root && name == "Join")),
                    Some(channel) if scalar_channel(channel) => {
                        match name {
                            "Receive" => !root && args.is_empty(),
                            "TrySend" | "ReceiveOr" => args.len() == 1 && scalar_arg(&args[0]) &&
                                self.expression(project, &args[0], names, root, false),
                            _ => false,
                        }
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

pub(super) fn denied(module: usize, span: Span) -> RuntimeError {
    RuntimeError::new(module, span, "unproved managed ordinary Task carrier")
        .with_code("E_TASK_CARRIER_UNPROVEN")
}

impl<H: Host> Vm<H> {
    pub(crate) fn in_managed_task_scope(&self) -> bool { self.managed_task_scope.is_some() }

    pub(crate) fn managed_task_access(&self, scope: &Arc<Scope>, root_only: bool) -> bool {
        let Some(attached) = self.managed_task_scope.as_ref() else { return false };
        let Some(scheduler) = self.scheduler.as_ref() else { return false };
        if !Arc::ptr_eq(attached, scope) || !scope.owns_scheduler(scheduler.queue().identity()) ||
            !self.project.as_ref().is_some_and(|project| scope.matches_project(project))
        {
            return false;
        }
        if self.in_worker {
            !root_only && self.managed_task_plan.is_none()
        } else {
            self.managed_task_plan.is_some() && scope.is_root(scheduler.queue().identity())
        }
    }

    pub(crate) fn enter_managed_task_worker(&mut self, scope: Arc<Scope>) {
        debug_assert!(self.in_worker && self.managed_task_plan.is_none());
        self.managed_task_scope = Some(scope);
    }

    pub(super) fn launch_managed_task(
        &mut self, module: usize, scopes: &mut Vec<HashMap<String, Value>>,
        expr: ExprId, call: Call<'_>, span: Span,
    ) -> Result<Value, RuntimeError> {
        let invalid = || denied(module, span);
        let scope = self.managed_task_scope.clone().ok_or_else(invalid)?;
        if !self.managed_task_access(&scope, true) {
            return Err(invalid());
        }
        let site = self.managed_task_plan.as_ref().and_then(|plan| plan.sites.get(&expr))
            .cloned().ok_or_else(invalid)?;
        let Some((target, args)) = call.arguments().split_first() else { return Err(invalid()) };
        if site.target != target.id || args.len() != site.captures.len() {
            return Err(invalid());
        }
        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        self.admit_builtin("Task.Launch", module, span)?;
        let Value::Fn(function) = self.eval(module, scopes, target)? else { return Err(invalid()) };
        if format!("m{}::{}", function.module, function.name) != site.worker {
            return Err(invalid());
        }
        let mut captures = Vec::with_capacity(args.len());
        for (argument, (id, carrier)) in args.iter().zip(site.captures) {
            if argument.id != id {
                return Err(invalid());
            }
            let value = self.eval(module, scopes, argument)?;
            let sent = match (carrier, value) {
                (Capture::Task, Value::ManagedTask(task)) if task.in_scope(&scope) =>
                    SendValue::ManagedTask(task),
                (Capture::ScalarChannel, value) => match SendValue::from_value(&value) {
                    Ok(handle @ SendValue::Handle { .. }) if
                        matches!(&handle, SendValue::Handle { name, .. } if name == "Channel") => handle,
                    _ => return Err(invalid()),
                },
                _ => return Err(invalid()),
            };
            captures.push(sent);
        }
        let reservation = self.ordinary_owner.as_ref().and_then(|owner| owner.reserve())
            .ok_or_else(invalid)?;
        let project = self.project.clone().ok_or_else(invalid)?;
        let observer = self.ensure_scheduler().submit_managed_task(
            scope, project, function.module, function.name.clone(), captures, reservation,
        ).ok_or_else(invalid)?;
        #[cfg(test)]
        if let Some(witness) = &mut self.managed_task_witness {
            witness.push(observer.weak());
        }
        Ok(Value::ManagedTask(observer))
    }
}
