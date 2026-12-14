//! A synchronous helper does not own a new queue or scope. Collect the
//! unshadowed source edges while lexical scopes are available, then certify
//! *all* references after every worker and its cleanup graph have been proved.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Calls = BTreeMap<String, BTreeSet<ExprId>>;

#[derive(Default)]
pub(super) struct Obligations {
    pub(super) starts: BTreeMap<ExprId, Span>,
    pub(super) main_calls: BTreeSet<ExprId>,
}

impl CheckedProject {
    pub fn is_async_driver(&self, key: &str) -> bool {
        self.async_driver_calls.contains_key(key)
    }

    /// The ID belongs to the invocation, not the callee identifier, the
    /// worker start inside the driver, or another call to a similar function.
    pub fn is_async_driver_call(&self, id: ExprId, module: usize, name: &str) -> bool {
        module == self.entry
            && !self.async_driver_calls.is_empty()
            && matches!(self.resolutions.get(id as usize),
                Some(Res::Fn {module: owner, name: target, is_extern: false, ..})
                    if *owner == module && target == name)
            && self
                .async_driver_calls
                .get(&format!("m{module}::{name}"))
                .is_some_and(|calls| calls.contains(&id))
    }
}

fn private_driver(f: &FnDef) -> bool {
    !f.is_async
        && !f.is_extern
        && !f.is_pub
        && f.name != "main"
        && f.key == format!("m{}::{}", f.module, f.name)
        && f.ret == Type::Void
        && matches!(f.params.as_slice(), [(_, Type::Int(IntTy::I64))])
        && f.annotations.is_empty()
        && f.type_params.is_empty()
        && f.generic_instance.is_none()
        && f.mutable_params.is_empty()
        && f.take_params.is_empty()
}

// The owner-free selection and signed accumulator bind in main. The retained
// variant's launch is unique to a private driver. Only the nested form
// needs two independent flags; its signature never blesses a simpler graph.
fn select_owner<'a>(
    project: &'a CheckedProject,
    worker: &FnDef,
    plan: &crate::ir::ContinuationPlan,
) -> Option<(ExprId, Option<&'a FnDef>)> {
    let mut starts = project
        .async_starts
        .iter()
        .filter(|(_, s)| s.target == worker.key);
    let (&id, launch) = starts.next()?;
    let unit = plan.unit_await.as_ref()?;
    if starts.next().is_some()
        || !unit.matches(project, worker, plan)
        || launch.result != crate::ir::AsyncOutput::Unit
        || worker.module != project.entry
    {
        return None;
    }
    // The two-use transport has its own closed lexical owner. It cannot
    // authorize a direct root let or any of the ordinary private drivers.
    if plan.is_scoped_select() {
        let scope = project.async_select_scope_for(&worker.key)?;
        return (scope.child_key() == worker.key && scope.start() == id).then_some((id, None));
    }
    let owned = matches!(plan.slots.last(), Some(crate::ir::ResumeSlot::RetainedArc));
    let main = project.main_key()?;
    let mut bindings = project.functions.values().filter_map(|f| {
        let body = f.body.as_ref()?;
        body.stmts.iter().find_map(|stmt| match stmt {
            Stmt::Let {
                mutable: false,
                ty: None,
                init,
                ..
            } if init.id == id => Some((f, init)),
            _ => None,
        })
    });
    let (root, expr) = bindings.next()?;
    let ExprKind::Call { callee, args } = &expr.kind else {
        return None;
    };
    if bindings.next().is_some()
        || !matches!(&callee.kind,ExprKind::Ident(n) if n==&worker.name)
        || root.module != project.entry
        || root.is_async
        || root.is_extern
        || root.is_pub
        || root.ret != Type::Void
        || !root.annotations.is_empty()
        || !root.type_params.is_empty()
        || root.generic_instance.is_some()
        || !root.mutable_params.is_empty()
        || !root.take_params.is_empty()
        || args.len() != worker.params.len()
        || args.iter().zip(&worker.params).any(|(arg, (_, ty))| {
            !matches!(arg.kind, ExprKind::Ident(_))
                || !matches!(project.resolutions.get(arg.id as usize), Some(Res::None))
                || project.types.get(arg.id as usize) != Some(ty)
        })
    {
        return None;
    }
    if plan.sites.iter().any(|s| s.alternate_task.is_some())
        && matches!(args.as_slice(), [_, left, right, _]
            if matches!((&left.kind, &right.kind), (ExprKind::Ident(a), ExprKind::Ident(b)) if a == b))
    {
        // Distinct identifiers still need the backend's handle identity check.
        return None;
    }
    if !owned {
        return (root.key == main && root.params.is_empty()).then_some((id, None));
    }
    let signature = if plan.is_unit_accumulator() {
        // The three-Task kernel returned above. The retained byte accumulator
        // has a single immutable driver start, never the read-only guard's ABI.
        matches!(root.params.as_slice(), [(_, Type::Int(IntTy::I64))])
    } else if plan.is_unit_range() {
        // Do not borrow the three-site linear driver's permission. Even
        // when the signatures coincide this range owns its sole start.
        match root.params.as_slice() {
            [(_, Type::Int(IntTy::I64))] => !plan.is_guarded_unit_range(),
            [(_, Type::Int(IntTy::I64)), (_, Type::Bool)] => plan.is_guarded_unit_range(),
            _ => false,
        }
    } else {
        match root.params.as_slice() {
            [(_, Type::Bool), (_, Type::Bool), (_, Type::Int(IntTy::I64))] => plan.is_unit_nested(),
            [(_, Type::Bool), (_, Type::Int(IntTy::I64))] => !plan.is_unit_nested(),
            _ => false,
        }
    };
    if root.key == main || root.key != format!("m{}::{}", root.module, root.name) || !signature {
        return None;
    }
    Some((id, Some(root)))
}

impl Obligations {
    pub(super) fn prove(mut self, project: &mut CheckedProject) -> Result<(), Vec<Diagnostic>> {
        let mut drains = project
            .resumable_tasks
            .iter()
            .filter(|(_, plan)| plan.is_single_target_sequence())
            .peekable();
        let error = |span, message: &str| {
            vec![Diagnostic::error_code(
                Some(project.modules[project.entry].source.clone()),
                span,
                "E_ASYNC_UNPROVEN",
                message,
            )]
        };
        // Neither the callback nor its observer is an authorized driver.
        // Even an exclusive launch choice needs every incoming edge proved.
        let mut drivers = Calls::new();
        for scope in project.async_scopes.values() {
            let Some(key) = scope.driver_key() else {
                continue;
            };
            if !project.functions.get(key).is_some_and(private_driver)
                || drivers.insert(key.to_owned(), BTreeSet::new()).is_some()
            {
                return Err(error(
                    project.functions[scope.parent_key()].span,
                    "a scoped handoff requires a single private synchronous driver",
                ));
            }
        }
        // Only a closed observer protocol can nominate an empty
        // signature. Do not widen the general three-site (int) driver.
        let observers = [
            project
                .async_failure
                .as_deref()
                .map(|f| (f.driver_key(), f.driver_call())),
            project
                .async_ancestor
                .as_deref()
                .map(|a| (a.driver_key(), a.driver_call())),
        ];
        for (key, call) in observers.into_iter().flatten() {
            if !self.main_calls.contains(&call)
                || drivers.insert(key.to_owned(), BTreeSet::new()).is_some()
            {
                return Err(error(
                    project.functions[key].span,
                    "a scoped observer needs one unshadowed root entry",
                ));
            }
        }
        let mut select_starts = BTreeMap::new();
        let mut graph_drivers = BTreeSet::new();
        for (key, plan) in project
            .resumable_tasks
            .iter()
            .filter(|(_, p)| p.is_unit_select() || p.is_unit_range())
        {
            let worker = &project.functions[key];
            if plan.is_scheduled_unit_range() {
                let Some(s) = project.async_scheduled_for(key).filter(|s| {
                    project.async_starts.len() == 2
                        && s.child_key() == key.as_str()
                        && s.matches(project)
                }) else {
                    return Err(error(worker.span,
                        "a scheduled Unit worker requires one root start and one inherited callback"));
                };
                select_starts.insert(key.clone(), (s.root_start(), Some(s.child_start())));
                continue;
            }
            let Some((site, driver)) = select_owner(project, worker, plan) else {
                return Err(error(
                    worker.span,
                    "a Unit graph needs one immutable root binding in its checked owner",
                ));
            };
            if let Some(f) = driver {
                if plan.is_unit_graph() || plan.is_unit_nested() || plan.is_unit_range() {
                    graph_drivers.insert(f.key.clone());
                }
                if self.starts.remove(&site).is_none()
                    || drivers.insert(f.key.clone(), BTreeSet::new()).is_some()
                {
                    return Err(error(
                        f.span,
                        "a retained selection needs its own private driver",
                    ));
                }
            }
            select_starts.insert(key.clone(), (site, None));
        }
        if self.starts.is_empty()
            && drains.peek().is_none()
            && drivers.is_empty()
            && select_starts.is_empty()
        {
            return Ok(());
        }
        // A full-capacity observer deliberately discards its handle. The
        // one bare start belongs to the root body itself, not a helper,
        // detached main invocation, nested region or named local.
        for (key, _) in drains {
            let mut starts = project
                .async_starts
                .iter()
                .filter(|(_, start)| start.target == *key);
            let direct = starts.next().is_some_and(|(&id, _)| {
                project
                    .main_key()
                    .and_then(|entry| project.functions[&entry].body.as_ref())
                    .is_some_and(|body| {
                        body.stmts
                            .iter()
                            .any(|stmt| matches!(stmt, Stmt::Expr(e) if e.id == id))
                    })
            });
            if !direct || starts.next().is_some() {
                return Err(error(
                    project.functions[key].span,
                    "a single-target Unit sequence needs one discarded direct call in main",
                ));
            }
        }
        // Only an immutable, root-level binding in a private synchronous
        // function can transfer this launch obligation to the enclosing main.
        for f in project
            .functions
            .values()
            .filter(|f| f.module == project.entry && private_driver(f))
        {
            let Some(body) = &f.body else { continue };
            for stmt in &body.stmts {
                let Stmt::Let {
                    init,
                    mutable: false,
                    ty: None,
                    ..
                } = stmt
                else {
                    continue;
                };
                if self.starts.remove(&init.id).is_none() {
                    continue;
                }
                let proved = project
                    .async_start(init.id)
                    .and_then(|start| project.continuation(&start.target))
                    .is_some_and(|plan| plan.unit_await.is_some() && plan.sites.len() == 3);
                if !proved || drivers.insert(f.key.clone(), BTreeSet::new()).is_some() {
                    return Err(error(
                        init.span,
                        "a synchronous driver must bind exactly one three-site Unit observer",
                    ));
                }
            }
        }
        if let Some((_, span)) = self.starts.first_key_value() {
            return Err(error(
                *span,
                "a non-main Unit start requires a private synchronous (int) driver and a root let",
            ));
        }

        // Index every resolved reference, including code after a return,
        // uncalled helpers, callbacks, spawn and Task.Launch operands.
        for (index, resolution) in project.resolutions.iter().enumerate() {
            let (module, name) = match resolution {
                Res::Fn { module, name, .. }
                | Res::FnRef { module, name }
                | Res::Extension { module, name }
                | Res::ReadWindow {
                    module,
                    reader: name,
                } => (*module, name),
                _ => continue,
            };
            if module != project.entry {
                continue;
            }
            let key = format!("m{module}::{name}");
            if name == "main" {
                return Err(error(
                    project.functions[&key].span,
                    "main owns a checked drain and cannot itself be called or passed as a value",
                ));
            }
            if select_starts.get(&key).is_some_and(|&(site, inherited)| {
                (site != index as ExprId && inherited != Some(index as ExprId))
                    || !matches!(
                        resolution,
                        Res::Fn {
                            is_extern: false,
                            ..
                        }
                    )
            }) {
                return Err(error(
                    project.functions[&key].span,
                    "a Unit graph cannot escape its checked start sites",
                ));
            }
            let Some(calls) = drivers.get_mut(&key) else {
                continue;
            };
            let id = index as ExprId;
            if !matches!(
                resolution,
                Res::Fn {
                    is_extern: false,
                    ..
                }
            ) || !self.main_calls.contains(&id)
            {
                return Err(error(
                    project.functions[&key].span,
                    "a synchronous driver requires an unshadowed direct statement in main",
                ));
            }
            // One source start may have several independent invocations,
            // but a driver embedded in a loop is not a top-level entry.
            if graph_drivers.contains(&key)
                && !project
                    .main_key()
                    .and_then(|main| project.functions.get(&main))
                    .and_then(|f| f.body.as_ref())
                    .is_some_and(|body| {
                        body.stmts
                            .iter()
                            .any(|stmt| matches!(stmt, Stmt::Expr(e) if e.id==id))
                    })
            {
                return Err(error(
                    project.functions[&key].span,
                    "a graph driver must be a direct top-level entry",
                ));
            }
            calls.insert(id);
        }
        for (key, calls) in &drivers {
            if calls.is_empty() {
                return Err(error(
                    project.functions[key].span,
                    "a synchronous driver is not called by main",
                ));
            }
        }
        project.async_driver_calls = drivers;
        if !project.complete_scope_entries(project.async_starts.len(), &project.async_driver_calls)
        {
            return Err(error(
                project.main_key().and_then(|key| project.functions.get(&key))
                    .map(|f| f.span).unwrap_or_default(),
                "a complete scoped drain requires disjoint workers and its exact ordered root entries",
            ));
        }
        if let Some(failure) = project.async_failure.as_deref() {
            if !failure.matches(project) {
                return Err(error(
                    project.functions[failure.driver_key()].span,
                    "the nested failure observer lost its checked entry or cleanup graph",
                ));
            }
        }
        if let Some(ancestor) = project.async_ancestor.as_deref() {
            if !ancestor.matches(project) {
                return Err(error(
                    project.functions[ancestor.driver_key()].span,
                    "the ancestor observer lost its checked entry or cleanup graph",
                ));
            }
        }
        Ok(())
    }
}
