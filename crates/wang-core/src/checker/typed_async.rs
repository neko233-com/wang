//! Check the isolated typed-async compiler as a single dialect. All ordinary
//! async declarations must be accounted for; only the existing proved unit
//! launch roots may keep their old continuation shape.
use super::*;
use crate::ir::{
    AsyncOutput, AsyncStart, Call, CallTarget, ChildStart, ContinuationPlan, Inputs, MatchPlan,
    PatternPlan, PayloadCase, ResumeSlot, TaskOutcomeCase, UnitAwait,
};

const CODE: &str = "E_ASYNC_UNPROVEN";
const I32: Type = Type::Int(IntTy::I32);

pub(super) fn is_outcome(ty: &Type) -> bool {
    matches!(ty, Type::PayloadEnum(key) if TaskOutcomeCase::is_key(key))
}

impl CheckedProject {
    pub fn async_start(&self, id: ExprId) -> Option<&AsyncStart> {
        self.async_starts.get(&id)
    }

    pub fn is_async_producer(&self, key: &str) -> bool {
        self.async_starts
            .values()
            .any(|start| start.result == AsyncOutput::Int32 && start.target == key)
    }
}

impl Checker {
    pub(super) fn reject_async(&mut self, span: Span, message: &str) -> Type {
        self.error_code(self.current_module, span, CODE, message);
        Type::Error
    }

    pub(super) fn project_async_start(
        &mut self,
        expr: &Expr,
        context: ExprContext,
        actual: Type,
    ) -> Type {
        let Some(Res::Fn { module, name, .. }) = self.resolutions.get(expr.id as usize) else {
            return actual;
        };
        let key = format!("m{module}::{name}");
        let Some(worker) = self.functions.get(&key) else {
            return actual;
        };
        if !worker.is_async {
            // Keep synchronous invocations distinct from queued starts. Only
            // a bare statement in the real entry function has this context.
            if self.async_entry
                && context == ExprContext::AsyncDiscard
                && *module == self.entry
                && !self.is_local(name)
                && self.lookup_global(*module, name).is_none()
                && matches!(&expr.kind, ExprKind::Call {callee,..} if matches!(&callee.kind, ExprKind::Ident(n) if n == name))
            {
                self.driver_obligations.main_calls.insert(expr.id);
            }
            return actual;
        }
        // Dropping a handle never transfers ownership away from its scope.
        let captured = matches!(worker.params.first(), Some((_, Type::Task)));
        // A bare call in a non-entry function is only a provisional
        // obligation. Both edges must belong to the same closed scoped
        // graph; neither a helper nor an async frame may shed a handle
        // merely by spelling the call as a statement.
        let nested = context == ExprContext::AsyncDiscard
            && !self.async_entry
            && self.current_module == self.entry
            && self.current_ret == Type::Void
            && worker.ret == Type::Void
            && matches!(
                (self.async_depth, worker.params.as_slice()),
                (0, [(_, Type::Task), (_, Type::Task), (_, Type::Channel(_))])
                    | (1, [(_, Type::Task)])
            );
        let discard = context == ExprContext::AsyncDiscard
            && self.async_entry
            && captured
            && worker.ret == Type::Void;
        // This is an obligation, not general permission to send task
        // expressions. The exact scoped callback and receiver are checked
        // after the child graph, including its effect closure, is known.
        // An unobserved call from an ordinary job is provisional. The
        // scheduled root must discharge this obligation at exactly its
        // one unlinked Launch callback, not at a general driver edge.
        let scheduled = context == ExprContext::AsyncDiscard
            && ContinuationPlan::scheduled_unit_candidate(worker);
        // A local timer carries no Task parameter. Its sole bound start
        // is still provisional until the scoped publication is certified.
        let scoped_timer = crate::ir::AsyncLocalDeadline::scoped_candidate(worker, self.entry);
        let bound_observer = UnitAwait::scoped_owner(worker) || scoped_timer;
        let scoped = (if bound_observer {
            context == ExprContext::AsyncBinding
        } else {
            context == ExprContext::ScopedSend || scheduled
        }) && !self.async_entry
            && self.current_module == self.entry
            && self.current_ret == Type::Void
            && self.async_depth == 0
            && (captured || scoped_timer)
            && worker.ret == Type::Void;
        if self.in_global_init
            || (bound_observer && !scoped)
            || (context != ExprContext::AsyncBinding && !discard && !scoped && !nested)
            || *module != self.current_module
            || self
                .allowed
                .as_ref()
                .is_some_and(|allowed| !allowed.contains("Task"))
            || self.is_local(name)
            || self.lookup_global(*module, name).is_some()
            || !matches!(&expr.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Ident(n) if n == name))
        {
            return self.reject_async(expr.span, "an ordinary async start needs Task capability and a private, unshadowed direct binding (discard only in main or on a proved scoped edge)");
        }
        if captured || scoped_timer {
            let ExprKind::Call { args, .. } = &expr.kind else {
                unreachable!()
            };
            for arg in args {
                if matches!(&arg.kind, ExprKind::Ident(n) if !self.is_local(n))
                    || !ContinuationPlan::pure_capture(arg, &self.resolutions[arg.id as usize])
                {
                    return self.reject_async(
                        arg.span,
                        "a Unit observer accepts only local captures or pure scalar literals",
                    );
                }
            }
        }
        let result = match AsyncResult::of(worker) {
            Some(AsyncResult::Unit) if self.async_entry => AsyncOutput::Unit,
            // Inline observer publication of a two-Task parent must
            // prove the entire ordered pair, not a one-slot C1 handoff.
            Some(AsyncResult::Unit) if nested || (scoped && matches!(
                worker.params.as_slice(), [(_, Type::Task), (_, Type::Task)]
            )) => {
                self.drain_starts.insert(expr.id, expr.span);
                AsyncOutput::Unit
            }
            Some(AsyncResult::Unit) if scoped => {
                self.scope_starts.insert(expr.id, expr.span);
                AsyncOutput::Unit
            }
            Some(AsyncResult::Unit) if captured && self.current_module == self.entry
                && self.async_depth == 0 && self.current_ret == Type::Void => {
                // Provisional only. The closed incoming-call proof is a
                // mandatory check after all function bodies are resolved.
                self.driver_obligations.starts.insert(expr.id, expr.span);
                AsyncOutput::Unit
            }
            Some(AsyncResult::Value(ty)) if *ty == I32 && self.async_depth > 0 && self.current_ret == Type::Void => AsyncOutput::Int32,
            _ => return self.reject_async(expr.span, "a Unit consumer needs main or its checked synchronous driver; only a consumer may start an int32 child"),
        };
        self.async_starts.insert(
            expr.id,
            AsyncStart {
                target: key,
                result,
            },
        );
        Type::Task
    }

    pub(super) fn checked_task_outcome(&mut self, operand: &Expr) -> Type {
        let output = match &operand.kind {
            ExprKind::Ident(name) => self.lookup_local(name).and_then(|v| v.task_output),
            // No general match-to-Task propagation. Only the first binding
            // in the recognized range can earn this provisional type. Both
            // captures must still be the original typed Unit parameters.
            ExprKind::Match { arms, .. }
                if self.unit_selector_operand == Some(operand.id)
                    && self.loop_depth == 1 && self.async_depth == 1
                    && arms.iter().all(|arm| matches!(&arm.result.kind,
                        ExprKind::Ident(n) if self.lookup_local(n).and_then(|v| v.task_output) == Some(AsyncOutput::Unit))) =>
            {
                Some(AsyncOutput::Unit)
            }
            _ => None,
        };
        match output {
            Some(AsyncOutput::Int32) => Type::PayloadEnum(TaskOutcomeCase::KEY.into()),
            Some(AsyncOutput::Unit) => Type::PayloadEnum(TaskOutcomeCase::UNIT_KEY.into()),
            None => self.reject_async(
                operand.span,
                "await a captured Task or the exact newly produced child, not an alias",
            ),
        }
    }

    pub(super) fn outcome_pattern(&self, callee: &Expr, outcome_key: &str) -> Option<PayloadCase> {
        let ExprKind::Field { base, name } = &callee.kind else {
            return None;
        };
        let (module, "TaskOutcome", None) = self.enum_qualifier(base)? else {
            return None;
        };
        let key = format!("m{module}::TaskOutcome");
        if self.enums.contains_key(&key)
            || self.structs.contains_key(&key)
            || self.functions.contains_key(&key)
            || self.interfaces.contains_key(&key)
        {
            return None;
        }
        TaskOutcomeCase::ALL
            .into_iter()
            .find(|case| case.name() == name)
            .map(|case| {
                if outcome_key == TaskOutcomeCase::UNIT_KEY {
                    case.unit_descriptor(module)
                } else {
                    case.descriptor(module)
                }
            })
    }
}

/// Prove the entire body before recording any executable typed root. In
/// particular, no ordinary evaluator may be selected for a rejected shape.
pub(super) fn check(
    project: &mut CheckedProject,
    drain_starts: std::collections::BTreeMap<ExprId, Span>,
    scope_starts: &mut std::collections::BTreeMap<ExprId, Span>,
) -> Result<(), Vec<Diagnostic>> {
    // Diagnose a proved cycle at the await itself, before any tentative
    // Unit plan is built. No authorization is installed in this pass.
    let ancestor = crate::ir::AsyncAncestor::prepare(project, scope_starts)?;
    let mut keys: Vec<_> = project
        .functions
        .values()
        .filter(|f| f.is_async)
        .map(|f| f.key.clone())
        .collect();
    keys.sort();
    let starts: HashSet<_> = project
        .async_starts
        .values()
        .map(|s| s.target.clone())
        .collect();
    let mut errors = Vec::new();
    let mut unit_roots = Vec::new();
    for key in keys {
        let f = &project.functions[&key];
        if project.continuation(&key).is_some()
            && !starts.contains(&key)
            && !(f.module == project.entry && f.name == "main")
            && !f
                .annotations
                .iter()
                .any(|a| matches!(a.name.as_str(), "test" | "Test"))
        {
            // LaunchResumable has already proved the complete legacy body.
            continue;
        }
        let proof = if !starts.contains(&key)
            || project.continuation(&key).is_some()
            || f.is_pub
            || f.is_extern
            || f.name == "main"
            || !f.annotations.is_empty()
            || !f.type_params.is_empty()
            || f.generic_instance.is_some()
            || !f.take_params.is_empty()
            || !f.mutable_params.is_empty()
            || f.key != format!("m{}::{}", f.module, f.name)
        {
            Err("expected a private, directly started, non-generic async free function".into())
        } else {
            prove_body(project, f)
        };
        match proof {
            Ok(plan) => {
                if let Some(unit) = plan.as_ref().filter(|p| p.unit_await.is_some()) {
                    unit_roots.push(crate::scoped_failure::Root {
                        module: f.module,
                        span: f.span,
                        target: key.clone(),
                        resume_sites: unit.unit_sites().map(|u| u.await_id).collect(),
                    });
                } else {
                    // The int32 pair still has two closed forms: scalar
                    // arithmetic and one terminal match with observation.
                    project.fallible_task_functions.insert(key.clone());
                }
                if let Some(plan) = plan {
                    project.resumable_tasks.insert(key, plan);
                }
            }
            Err(message) => errors.push(Diagnostic::error_code(
                Some(project.modules[f.module].source.clone()),
                f.span,
                CODE,
                message,
            )),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    if let Some(path) = ancestor {
        path.finish(project)?;
    }
    // The parent cleanup scan may follow precisely one certified launch
    // edge. Its child still gets its own independent, full closure scan.
    // A root timer receipt must be established before considering the
    // same one-Task layout as a nested child. No general exemption.
    crate::ir::AsyncTimerObserver::claim(project)?;
    crate::ir::AsyncLocalDeadline::claim(project, scope_starts)?;
    crate::ir::check_typed_drain(project, drain_starts)?;
    if !unit_roots.is_empty() {
        let closure = crate::scoped_failure::check(project, unit_roots)?;
        project.fallible_task_functions.extend(closure);
        for timer in project.async_timer_observers.values() {
            if !timer.matches(project) {
                let worker = &project.functions[timer.worker_key()];
                return Err(vec![Diagnostic::error_code(Some(project.modules[worker.module].source.clone()),
                    worker.span, CODE, "external timer observation lost its checked origin or failure route")]);
            }
        }
        if let Some(drain) = project.async_drain.as_deref() {
            if !drain.matches(project) {
                let worker = &project.functions[drain.parent_key()];
                return Err(vec![Diagnostic::error_code(
                    Some(project.modules[worker.module].source.clone()),
                    worker.span,
                    CODE,
                    "the nested Unit drain lost its checked continuation or cleanup graph",
                )]);
            }
        }
    }
    Ok(())
}

fn prove_body(project: &CheckedProject, f: &FnDef) -> Result<Option<ContinuationPlan>, String> {
    let body = &f.body.as_ref().ok_or("missing async body")?.stmts;
    if matches!(f.params.first(), Some((_, Type::Task))) {
        return prove_unit(project, f, body).map(Some);
    }
    let Some((input, Type::Int(IntTy::I32))) = f.params.first() else {
        return Err("a typed worker requires an int32 input".into());
    };
    if f.ret == I32 {
        let [Stmt::Return {
            value: Some(value), ..
        }] = body.as_slice()
        else {
            return Err("a typed producer requires one explicit int32 return".into());
        };
        if f.params.len() != 1
            || project.types[value.id as usize] != I32
            || !scalar(project, value, Some(input), true)
        {
            return Err(
                "an int32 producer may only compute from its input and integer literals".into(),
            );
        }
        return Ok(None);
    }
    if crate::ir::AsyncLocalDeadline::candidate(f, project.entry).is_some() {
        let unit = prove_unit_pair(project, f, &body[2..])?;
        return ContinuationPlan::for_unit_deadline(project, f, unit).map(Some);
    }
    let slots = match f.params.as_slice() {
        [_] => vec![ResumeSlot::Scalar],
        [_, (_, Type::Channel(ty))] if **ty == I32 => vec![ResumeSlot::Scalar, ResumeSlot::Channel],
        _ => return Err("a consumer accepts int32 and at most one Channel<int32>".into()),
    };
    let [Stmt::Let {
        name: child,
        mutable: false,
        ty: None,
        init: start,
        ..
    }, Stmt::Let {
        name: outcome,
        mutable: false,
        ty: None,
        init: wait,
        ..
    }, Stmt::Let {
        name: result,
        mutable: false,
        init: matched,
        ..
    }, Stmt::Expr(observe)] = body.as_slice()
    else {
        return Err("expected one immutable local child, immediate await, exhaustive outcome match and observation".into());
    };
    let Some(AsyncStart {
        target,
        result: AsyncOutput::Int32,
    }) = project.async_start(start.id)
    else {
        return Err("await requires a newly created int32 child in this scope".into());
    };
    let ExprKind::Call { args, .. } = &start.kind else {
        return Err("missing child call".into());
    };
    let [arg] = args.as_slice() else {
        return Err("expected one child argument".into());
    };
    if project.types[arg.id as usize] != I32 || !scalar(project, arg, Some(input), false) {
        return Err("the child argument must be the int32 input or a literal".into());
    }
    let Res::Compute { op } = project.resolutions[wait.id as usize] else {
        return Err("missing checked await".into());
    };
    if !matches!(op.bind(wait)?, Inputs::AwaitChildI32(operand) if local(project,operand,child))
        || !matches!(&project.types[wait.id as usize], Type::PayloadEnum(key) if key == TaskOutcomeCase::KEY)
    {
        return Err("await the exact newly produced child, not a status or Join result".into());
    }
    let plan = MatchPlan::checked(matched, &project.resolutions).ok_or("missing outcome match")?;
    if !local(project, plan.subject, outcome) || project.types[matched.id as usize] != I32 {
        return Err("match the delivered outcome directly into an int32 binding".into());
    }
    let mut mask = 0;
    for arm in plan.arms() {
        let PatternPlan::PayloadCase(case, binding) = arm.pattern else {
            return Err("match all three TaskOutcome cases explicitly".into());
        };
        if arm.guard.is_some()
            || case.enum_key() != TaskOutcomeCase::KEY
            || case.owner_module() != f.module
            || !scalar(project, arm.result, binding, false)
        {
            return Err(
                "each outcome arm must select its int32 payload or a literal without guards".into(),
            );
        }
        mask |= 1 << case.ordinal();
    }
    if mask != 0b111 {
        return Err("missing terminal outcome case".into());
    }
    let observation = Call::lower(observe, &project.resolutions[observe.id as usize])
        .ok_or("missing observation call")?;
    let valid_target = match observation.target {
        CallTarget::Builtin("Io.Println") => true,
        CallTarget::BuiltinMethod {
            name: "TrySend",
            receiver,
        } => f
            .params
            .get(1)
            .is_some_and(|(name, _)| local(project, receiver, name)),
        _ => false,
    };
    if !valid_target || !matches!(observation.arguments(), [v] if local(project,v,result)) {
        return Err(
            "observe the matched int32 using Io.Println or the captured channel's TrySend".into(),
        );
    }
    let child = ChildStart {
        producer: start.id,
        target: target.clone(),
        binding: child.clone(),
        await_id: wait.id,
        operand: arg.id,
    };
    ContinuationPlan::for_typed_child(child, slots, wait, body.len()).map(Some)
}

/// A direct Unit graph cannot borrow the legacy launcher's admission.
/// Collect root waits only. Any hidden await is still rejected by the
/// complete cleanup walk, including helper and unreachable statements.
fn prove_unit(
    project: &CheckedProject,
    f: &FnDef,
    body: &[Stmt],
) -> Result<ContinuationPlan, String> {
    // A suspending branch is not a linear pair: the two arm waits
    // occupy distinct lexical regions and only one is ever executed.
    let waits = |arm: &Block| arm.stmts.iter().any(|s|
        matches!(s, Stmt::Let { init, .. } if matches!(init.kind, ExprKind::Await(_))));
    // A suspended range is a bounded repeat, not a sequence with
    // a hidden wait. Its guarded transfer must preserve the Range ID.
    if body.iter().any(|stmt| matches!(stmt, Stmt::For {body,..} if waits(body))) {
        return ContinuationPlan::for_unit_range(project, f, |step| prove_unit_pair(project, f, step));
    }
    for (index, statement) in body.iter().enumerate() {
        let Stmt::If { then_block, else_block, .. } = statement else { continue };
        if !waits(then_block) && !else_block.as_ref().is_some_and(waits) {
            continue;
        }
        let other = else_block.as_ref().ok_or("a Unit selection requires both arms")?;
        // A selection inside the true arm is not a second root choice.
        // Only its closed, two-level catalogue may interpret these pairs.
        if then_block.stmts.iter().any(|s| matches!(s, Stmt::If { .. })) {
            return ContinuationPlan::for_unit_nested(project, f, |step| {
                prove_unit_pair(project, f, step)
            });
        }
        // The merge of the first selection may be a second decision.
        // Preserve lexical pre-order; a nested selection never enters this
        // route merely by having the same total number of awaits.
        if body.iter().filter(|s| matches!(s, Stmt::If { .. })).count() == 2 {
            let mut units = Vec::new();
            for (ordinal, stmt) in body.iter().enumerate() {
                match stmt {
                    Stmt::Let { init, .. } if matches!(init.kind, ExprKind::Await(_)) => {
                        units.push(prove_unit_pair(project, f, &body[ordinal..])?);
                    }
                    Stmt::If { then_block, else_block: Some(no), .. } => {
                        units.push(prove_unit_pair(project, f, &then_block.stmts)?);
                        units.push(prove_unit_pair(project, f, &no.stmts)?);
                    }
                    Stmt::If { .. } => return Err("each sequential decision requires both arms".into()),
                    _ => {}
                }
                if units.len() > crate::ir::MAX_RESUME_SITES {
                    return Err("a Unit continuation exceeds eight suspension sites".into());
                }
            }
            return ContinuationPlan::for_unit_graph(project, f, units);
        }
        return ContinuationPlan::for_unit_select(project, f, [
            prove_unit_pair(project, f, body)?,
            prove_unit_pair(project, f, &then_block.stmts)?,
            prove_unit_pair(project, f, &other.stmts)?,
            prove_unit_pair(project, f, &body[index + 1..])?,
        ]);
    }
    let mut pairs = Vec::new();
    for (ordinal, statement) in body.iter().enumerate() {
        if matches!(statement, Stmt::Let {init,..} if matches!(init.kind,ExprKind::Await(_))) {
            if pairs.len() == crate::ir::MAX_RESUME_SITES {
                return Err("a Unit continuation exceeds eight suspension sites".into());
            }
            let unit = prove_unit_pair(project, f, &body[ordinal..])?;
            pairs.push((ordinal, unit));
        }
    }
    ContinuationPlan::for_unit_await(project, f, pairs)
}

fn prove_unit_pair(
    project: &CheckedProject,
    f: &FnDef,
    body: &[Stmt],
) -> Result<UnitAwait, String> {
    let [Stmt::Let {
        name: outcome,
        mutable: false,
        ty: None,
        init: wait,
        ..
    }, Stmt::Let {
        name: result,
        mutable: false,
        init: matched,
        ..
    }, ..] = body
    else {
        return Err("a Unit observer must start with one await and a terminal match".into());
    };
    if f.ret != Type::Void
        || outcome == result
        || f.params
            .iter()
            .any(|(name, _)| name == outcome || name == result)
    {
        return Err("a Unit observer must preserve its captured bindings and return void".into());
    }
    let Res::Compute { op } = project.resolutions[wait.id as usize] else {
        return Err("missing checked Unit await".into());
    };
    let Inputs::AwaitUnit(operand) = op.bind(wait)? else {
        return Err("await the captured Task, not a status or Join result".into());
    };
    let plan = UnitAwait::terminal_match(project, f.module, matched)
        .ok_or("explicitly match the three nominal Unit cases without guards or payloads")?;
    if !local(project, plan.subject, outcome)
        || !matches!(&project.types[wait.id as usize], Type::PayloadEnum(key) if key == TaskOutcomeCase::UNIT_KEY)
    {
        return Err("match this Unit delivery directly".into());
    }
    let projection = &project.types[matched.id as usize];
    for arm in plan.arms() {
        let literal = match projection {
            Type::Bool => matches!(arm.result.kind, ExprKind::Bool(_)),
            Type::Int(IntTy::I32) => scalar(project, arm.result, None, false),
            _ => false,
        };
        if !literal {
            return Err("each Unit arm must select a bool or int32 literal".into());
        }
    }
    let binding = match &operand.kind {
        ExprKind::Ident(name) => name,
        // The primary binding names the true arm. The operand ID belongs
        // to the entire match, never to either individual Task expression.
        ExprKind::Match { .. } if ContinuationPlan::unit_selector_candidate(f) == Some(operand.id) => &f.params[1].0,
        _ => return Err("a Unit wait requires the exact captured Task".into()),
    };
    Ok(UnitAwait {
        binding: binding.clone(),
        await_id: wait.id,
        operand: operand.id,
        match_id: matched.id,
        subject_id: plan.subject.id,
    })
}

fn local(project: &CheckedProject, e: &Expr, name: &str) -> bool {
    matches!(&e.kind,ExprKind::Ident(n) if n==name)
        && matches!(project.resolutions[e.id as usize], Res::None)
}

fn scalar(project: &CheckedProject, e: &Expr, name: Option<&str>, arithmetic: bool) -> bool {
    match &e.kind {
        ExprKind::Int(_) => true,
        ExprKind::Ident(_) => name.is_some_and(|n| local(project, e, n)),
        ExprKind::Unary {
            op: UnOp::Neg,
            expr,
        } => matches!(&expr.kind, ExprKind::Int(_)),
        ExprKind::Binary {
            op: BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod,
            left,
            right,
        } if arithmetic => scalar(project, left, name, true) && scalar(project, right, name, true),
        _ => false,
    }
}
