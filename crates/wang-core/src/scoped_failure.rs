//! Closed checked call graphs for recoverable Wang Panic in a task.
//! Unproven calls fail at check time rather than continue from a dummy return.
use std::collections::BTreeSet;

use crate::ast::{Expr, ExprKind, StrSeg};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::ir::{executable_body, Body, Call, CallTarget, Place, Statement, Store, TaskOutcomeCase, UnitAwait};
use crate::source::{Diagnostic, Span};
use crate::types::Type;

pub(crate) struct Root {
    pub module: usize,
    pub span: Span,
    pub target: String,
    pub resume_sites: Vec<crate::ast::ExprId>,
}

pub(crate) fn check(
    project: &CheckedProject,
    mut roots: Vec<Root>,
) -> Result<BTreeSet<String>, Vec<Diagnostic>> {
    roots.sort_by_key(|r| (r.module, r.span.start));
    let mut checked = BTreeSet::new();
    let mut diagnostics = Vec::new();
    for root in roots {
        let unit = project.continuation(&root.target)
            .filter(|plan| plan.unit_await.is_some() || plan.child_start.is_some()).map(|plan| (root.module, plan));
        let mut scan = Scan {
            unit,
            entry: false,
            project,
            todo: vec![root.target.clone()],
            resume_sites: &root.resume_sites,
            deadline_start: None,
        };
        let mut visited = BTreeSet::new();
        while let Some(key) = scan.todo.pop() {
            if !visited.insert(key.clone()) {
                continue;
            }
            let result = match project.functions.get(&key) {
                Some(f) => scan.function(f, key == root.target),
                None => Err("missing checked function".into()),
            };
            if let Err(why) = result {
                let (code, name) = if unit.is_some_and(|(_, plan)| plan.child_start.is_some()) {
                    ("E_ASYNC_UNPROVEN", "ordinary int32 child consumer")
                } else if unit.is_some() {
                    ("E_ASYNC_UNPROVEN", "ordinary Unit observer")
                } else if !root.resume_sites.is_empty() {
                    ("E_TASK_RESUME_UNPROVEN", "Task.LaunchResumable")
                } else {
                    ("E_TASK_FAILURE_UNPROVEN", "Task.LaunchFallible")
                };
                diagnostics.push(Diagnostic::error_code(
                    Some(project.modules[root.module].source.clone()),
                    root.span, code,
                    format!("`{name}` cannot prove a closed Panic return path through `{key}`: {why}"),
                ));
                break;
            }
        }
        checked.extend(visited);
    }
    if diagnostics.is_empty() {
        Ok(checked)
    } else {
        Err(diagnostics)
    }
}

// The caller has separately limited admission to a single checked leaf.
pub(crate) fn checks_leaf_cleanup(project: &CheckedProject, worker: &FnDef) -> bool {
    let mut scan = Scan { project, todo: Vec::new(), resume_sites: &[], deadline_start: None, unit: None, entry: false };
    scan.function(worker, true).is_ok() && scan.todo.is_empty()
}

struct Scan<'a> {
    project: &'a CheckedProject,
    todo: Vec<String>,
    resume_sites: &'a [crate::ast::ExprId],
    deadline_start: Option<&'a crate::ir::DeadlineStart>,
    // Keep typed restrictions through synchronous helpers; only the
    // outer worker owns the site's checked, non-executable patterns.
    unit: Option<(usize, &'a crate::ir::ContinuationPlan)>,
    entry: bool,
}

fn own(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Arc(_) | Type::Rc(_) | Type::Weak(_) | Type::Arena | Type::ArenaRef(_)
    )
}

impl Scan<'_> {
    fn function(&mut self, f: &FnDef, entry: bool) -> Result<(), String> {
        self.entry = entry;
        if entry && self.unit.is_some_and(|(_, plan)| plan.child_start.is_some()
            && !plan.child_sites().map(|child| child.await_id).eq(self.resume_sites.iter().copied()))
        {
            return Err("the failure root must cover the ordered child deliveries".into());
        }
        if f.is_extern
            || (f.is_async && !(entry && !self.resume_sites.is_empty()))
            || !f.type_params.is_empty()
            || own(&f.ret)
            || f.params
                .iter()
                .any(|(_, ty)| own(ty) && !(entry && matches!(ty, Type::Arc(_))))
        {
            return Err("requires a synchronous free-function frame without owned helper operands or result".into());
        }
        let body = executable_body(self.project, f)
            .map_err(|error| error.to_string())?
            .ok_or("missing Wang body")?;
        self.deadline_start = self.project.continuation(&f.key)
            .filter(|_| !self.resume_sites.is_empty() && entry)
            .and_then(|plan| plan.deadline_start.as_ref());
        self.block(body)
    }

    fn block(&mut self, block: &Body) -> Result<(), String> {
        // The legacy failure closure covers executable synchronous paths.
        // Resumption separately proves its entire source-shaped body and
        // approved await locations, even after an unconditional transfer.
        let instructions = if !self.resume_sites.is_empty() {
            &block.instructions
        } else {
            block.executable_prefix()
        };
        for instruction in instructions {
            match &instruction.op {
                Statement::Bind { init, .. } => self.expr(init, true)?,
                Statement::PropagateResult { .. } => {
                    return Err("Result.Try is not a checked scoped task return edge".into());
                }
                Statement::Evaluate(expr) => self.expr(expr, false)?,
                Statement::Assign(store) => self.store(store)?,
                Statement::Return(value) => {
                    if let Some(value) = value {
                        self.expr(value, false)?;
                    }
                }
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    self.expr(condition, false)?;
                    self.block(if_true)?;
                    if let Some(body) = if_false {
                        self.block(body)?;
                    }
                }
                Statement::While { condition, body, .. } => {
                    self.expr(condition, false)?;
                    self.block(body)?;
                }
                Statement::Range { bounds, body, .. } => {
                    self.expr(&bounds.start, false)?;
                    self.expr(&bounds.end, false)?;
                    self.block(body)?;
                }
                Statement::Scope(inner) => self.block(inner)?,
                Statement::Jump(_) => {}
                Statement::Spawn(_) => {
                    return Err("detached spawn is not a checked return edge".into())
                }
            }
        }
        Ok(())
    }

    fn store(&mut self, store: &Store) -> Result<(), String> {
        if own(&store.ty) {
            return Err("ownership reassignment has no checked abrupt cleanup edge".into());
        }
        // Store operands are the evaluated expressions, not the write itself.
        // A static global destination has no locator operand, and plain index
        // writes expose only their base and index, so check the place directly.
        if matches!(store.destination(), Place::PackedRecord { .. }) {
            return Err("packed row replacement is outside scoped failure execution".into());
        }
        if !self.resume_sites.is_empty()
            && matches!(store.destination(), Place::Global { .. } | Place::Index { .. })
        {
            return Err("globals and unguarded aggregate operations are outside the resumable tail".into());
        }
        for expr in store.operands() {
            self.expr(expr, false)?;
        }
        Ok(())
    }

    fn expr(&mut self, e: &Expr, local: bool) -> Result<(), String> {
        if self.resume_sites.contains(&e.id) {
            if let Some((_, plan)) = self.unit.filter(|(_, p)| p.child_start.is_some()) {
                if !self.entry || !plan.child_sites().any(|child| {
                    child.await_id == e.id && matches!(&e.kind, ExprKind::Await(arg)
                        if arg.id == child.await_operand()
                            && matches!(&arg.kind, ExprKind::Ident(name) if name == &child.binding))
                }) {
                    return Err("a delivery must belong to the exact checked child operand".into());
                }
            }
            return Ok(()); // checked Task join is supplied by the scheduler, never called
        }
        let ty = &self.project.types[e.id as usize];
        let res = &self.project.resolutions[e.id as usize];
        if let Some((_, plan)) = self.unit {
            if plan.child_start.is_some() {
                if let Some(child) = plan.child_sites().find(|child| self.entry && e.id == child.producer) {
                    // Only this exact asynchronous edge has its own checked
                    // producer frame. The argument is still caller code.
                    let argument = child.checked_argument(self.project, e)
                        .ok_or("the child call no longer matches its validated start")?;
                    return self.expr(argument, false);
                }
                if matches!(ty, Type::PayloadEnum(key) if key == TaskOutcomeCase::KEY)
                    && (!self.entry || !plan.child_sites().any(|child| child.subject_id() == e.id))
                {
                    return Err("a child delivery cannot escape its terminal match".into());
                }
            }
            if matches!(ty, Type::PayloadEnum(key) if key == TaskOutcomeCase::UNIT_KEY)
                && (!self.entry || !plan.unit_sites().any(|u| u.subject_id == e.id))
            {
                return Err("the Unit delivery cannot escape its checked terminal match".into());
            }
        }
        if let Some(start) = self.deadline_start {
            if matches!(&e.kind, ExprKind::Ident(name) if name == &start.binding) {
                return Err("the local deadline cannot escape its single checked await".into());
            }
            if start.producer == e.id {
                let Some(call) = Call::lower(e, res) else { return Err("missing checked deadline call".into()); };
                let [delay] = call.arguments() else { return Err("invalid checked deadline operand".into()); };
                if !matches!(call.target, CallTarget::Builtin("Task.AfterMs")) {
                    return Err("invalid checked deadline producer".into());
                }
                return self.expr(delay, false);
            }
        }
        if !self.resume_sites.is_empty() && (
            matches!(res, Res::Global { .. } | Res::StructCtor { .. })
                || matches!(e.kind, ExprKind::BytesLit(_) | ExprKind::Index { .. } | ExprKind::Array(..) | ExprKind::StructLit { .. })
                || matches!(ty, Type::Arc(_)) && crate::ir::ContinuationPlan::slot(ty).is_none()
        ) {
            return Err("globals and unguarded aggregate operations are outside the resumable tail".into());
        }
        if own(ty)
            && !(matches!(e.kind, ExprKind::Ident(_))
                || (local && matches!(e.kind, ExprKind::Call { .. })))
        {
            return Err(
                "a partially evaluated ownership temporary has no checked cleanup edge".into(),
            );
        }
        match &e.kind {
            ExprKind::Call { .. } => {
                let call = Call::lower(e, res).ok_or("unchecked or dynamic call")?;
                if let Some(assertion) = call.assertion()? {
                    if !self.resume_sites.is_empty() {
                        return Err("nested tasks, assertions, sleeps and channel creation are outside the resumable tail".into());
                    }
                    for operand in assertion.operands() {
                        self.expr(operand, false)?;
                    }
                    return Ok(());
                }
                match call.target {
                    CallTarget::Function { module, name, is_extern: false } => {
                        let key = format!("m{module}::{name}");
                        let target = self.project.functions.get(&key).ok_or("unresolved helper")?;
                        // A nested child is an independent checked root, not a
                        // synchronous helper. Still walk every operand below.
                        let nested = target.is_async && self.entry && self.unit.is_some()
                            && self.project.owns_resumed_start(e.id, &key, self.resume_sites);
                        if (target.is_async && !nested) || (!self.resume_sites.is_empty()
                            && (!target.take_params.is_empty() || !target.mutable_params.is_empty()))
                        {
                            return Err("async, take or var-parameter helper is outside this closed return graph".into());
                        }
                        if own(&target.ret) || target.params.iter().any(|(_, ty)| own(ty)) {
                            return Err("owned helper arguments or result lack a checked temporary cleanup edge".into());
                        }
                        if !nested {
                            self.todo.push(key);
                        }
                    }
                    CallTarget::Simd(op) if self.resume_sites.is_empty() && !op.ordinary_value_only() => {}
                    CallTarget::Simd(op) if op.ordinary_value_only() => {
                        return Err(format!("{} is outside checked scoped task execution", op.name()));
                    }
                    CallTarget::Builtin("Task.LaunchFallible"
                        | "Time.SleepMs" | "Channel.Create" | "Channel.Buffered" | "Channel.Select" | "Channel.Unlimited")
                        if !self.resume_sites.is_empty() =>
                    {
                        return Err("nested tasks, assertions, sleeps and channel creation are outside the resumable tail".into());
                    }
                    CallTarget::Builtin("Task.LaunchResumable") if self.unit.is_some() => {
                        return Err("a Unit observer cannot start a nested legacy continuation".into());
                    }
                    CallTarget::Builtin("Task.LaunchResumable") => {
                        // The named worker has a separate checked continuation
                        // plan. This call forks only pure validated capture operands;
                        // child terminal cleanup owns the scope ticket.
                        for operand in call.arguments().iter().skip(1) {
                            self.expr(operand, false)?;
                        }
                        return Ok(());
                    }
                    CallTarget::Builtin("Task.LaunchFallible") => {
                        // This named worker is independently checked at its own
                        // launch site, not executed in the current frame.
                        for operand in call.arguments().iter().skip(1) {
                            if own(&self.project.types[operand.id as usize]) {
                                return Err("owned nested task arguments are outside the checked closure".into());
                            }
                            self.expr(operand, false)?;
                        }
                        return Ok(());
                    }
                    CallTarget::Builtin("Panic" | "Io.Print" | "Io.Println" | "Len" | "ToString" | "Channel.Create" | "Channel.Buffered"
                        | "Channel.Select" | "Channel.Unlimited" | "Time.NowMs" | "Time.SleepMs"
                        | "Task.DeadlineFailureCode") => {}
                    CallTarget::Builtin("Arc.New") if local => {}
                    CallTarget::BuiltinMethod { name, receiver } if match &self.project.types[receiver.id as usize] {
                        Type::Task | Type::Channel(_) if self.resume_sites.is_empty() => true,
                        // Only this already-proved owner can be joined synchronously:
                        // it must return false before waiting. Walk the receiver too.
                        Type::Task if name == "Join" && self.entry => self.unit.is_some_and(|(_, plan)| {
                            self.project.async_ancestor_site(e.id).is_some_and(|a| {
                                a.join() == e.id && a.join_receiver() == receiver.id
                                    && self.resume_sites == [a.await_id()]
                                    && self.project.continuation(a.child_key()) == Some(plan)
                            })
                        }),
                        Type::Task => matches!(name, "IsDone" | "IsCompleted" | "IsCancelled" | "IsFailed"),
                        Type::Channel(_) => name == "TrySend",
                        Type::Arc(_) => matches!(name, "Get" | "StrongCount") || (name == "Clone" && local),
                        _ => false,
                    } => {}
                    CallTarget::Builtin(name) | CallTarget::BuiltinMethod { name, .. } => {
                        return Err(format!("builtin `{name}` has no verified synchronous cleanup edge"));
                    }
                    _ => return Err("dynamic, foreign, method-dispatch or callback return is outside this scope".into()),
                }
                for operand in call.operands() {
                    self.expr(operand, false)?;
                }
            }
            ExprKind::Await(_) => {
                return Err("await is outside the checked synchronous closure".into())
            }
            ExprKind::Str(parts) => {
                for part in parts {
                    if let StrSeg::Expr(value) = part {
                        self.expr(value, false)?;
                    }
                }
            }
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => self.expr(expr, false)?,
            ExprKind::Binary { left, right, .. }
            | ExprKind::Range {
                start: left,
                end: right,
            }
            | ExprKind::Index {
                base: left,
                index: right,
            } => {
                self.expr(left, false)?;
                self.expr(right, false)?;
            }
            ExprKind::Field { base, .. } => self.expr(base, false)?,
            ExprKind::Array(values) => {
                for value in values {
                    self.expr(value, false)?;
                }
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, value) in fields {
                    self.expr(value, false)?;
                }
            }
            ExprKind::Match { subject, arms } => {
                let projection = self.unit.and_then(|(module, plan)| {
                    plan.unit_sites().find(|u| e.id == u.match_id).map(|u| (module, u))
                });
                let unit_patterns = match projection {
                    Some((module, unit)) if self.entry => {
                        if !self.resume_sites.contains(&unit.await_id) || subject.id != unit.subject_id
                            || UnitAwait::terminal_match(self.project, module, e).is_none()
                        {
                            return Err("Unit terminal patterns no longer match the checked await".into());
                        }
                        true
                    }
                    _ => match self.unit.and_then(|(m, p)| {
                        p.child_sites().find(|child| e.id == child.match_id()).map(|c| (m, c))
                    }) {
                        Some((module, child)) if self.entry => {
                            if !self.resume_sites.contains(&child.await_id)
                                || child.subject_id() != subject.id
                                || !child.matches_projection(self.project, module, e)
                            {
                                return Err("child terminal patterns no longer match the checked await".into());
                            }
                            true
                        }
                        _ => false,
                    },
                };
                self.expr(subject, false)?;
                for arm in arms {
                    if !unit_patterns {
                        let mut issue = None;
                        arm.pattern.visit(&mut |e| {
                            if issue.is_none() {
                                issue = self.expr(e, false).err();
                            }
                        });
                        if let Some(why) = issue {
                            return Err(why);
                        }
                    }
                    if let Some(guard) = &arm.guard {
                        self.expr(guard, false)?;
                    }
                    self.expr(&arm.result, false)?;
                }
            }
            ExprKind::Int(_)
            | ExprKind::WideInt(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::BytesLit(_)
            | ExprKind::Ident(_)
            | ExprKind::EnumVariant { .. } => {}
        }
        Ok(())
    }
}
