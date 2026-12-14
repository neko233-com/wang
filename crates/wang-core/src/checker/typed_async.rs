//! Check the isolated typed-async compiler as a single dialect. All ordinary
//! async declarations must be accounted for; only the existing proved unit
//! launch roots may keep their old continuation shape.
use super::*;
use crate::ir::{
    AsyncOutput, AsyncStart, Call, CallTarget, ChildStart, ContinuationPlan, Inputs, MatchPlan,
    PatternPlan, PayloadCase, ResumeSlot, TaskOutcomeCase,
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
        let Some(worker) = self.functions.get(&key).filter(|f| f.is_async) else {
            return actual;
        };
        if self.in_global_init
            || context != ExprContext::AsyncBinding
            || *module != self.current_module
            || self
                .allowed
                .as_ref()
                .is_some_and(|allowed| !allowed.contains("Task"))
            || self.is_local(name)
            || self.lookup_global(*module, name).is_some()
            || !matches!(&expr.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Ident(n) if n == name))
        {
            return self.reject_async(expr.span, "an ordinary async start needs Task capability and a private, unshadowed direct call in an inferred immutable binding");
        }
        if matches!(worker.params.first(), Some((_, Type::Task))) {
            let ExprKind::Call { args, .. } = &expr.kind else {
                unreachable!()
            };
            for arg in args {
                if !matches!(&arg.kind, ExprKind::Ident(n) if self.is_local(n))
                    || !ContinuationPlan::pure_capture(arg, &self.resolutions[arg.id as usize])
                {
                    return self.reject_async(
                        arg.span,
                        "a Unit observer accepts only existing local captures",
                    );
                }
            }
        }
        let result = match AsyncResult::of(worker) {
            Some(AsyncResult::Unit) if self.async_entry => AsyncOutput::Unit,
            Some(AsyncResult::Value(ty)) if *ty == I32 && self.async_depth > 0 && self.current_ret == Type::Void => AsyncOutput::Int32,
            _ => return self.reject_async(expr.span, "only main may start a unit consumer and only that consumer may start an int32 child"),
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
pub(super) fn check(project: &mut CheckedProject) -> Result<(), Vec<Diagnostic>> {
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
                // Closed forms only: scalar arithmetic or a terminal match
                // followed by a bounded observation. No unchecked helper or
                // partially initialized owned temporary on any return edge.
                project.fallible_task_functions.insert(key.clone());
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
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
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

/// Prove a one-shot, existing Task capture. The worker may only inspect the
/// terminal and perform one nonblocking observation. In particular, neither
/// obtaining a second task nor evaluating a potentially trapping helper is
/// possible on an unproved cleanup path.
fn prove_unit(
    project: &CheckedProject,
    f: &FnDef,
    body: &[Stmt],
) -> Result<ContinuationPlan, String> {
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
    }, tail] = body
    else {
        return Err(
            "a Unit observer requires one await, a terminal match and one observation".into(),
        );
    };
    if f.ret != Type::Void
        || outcome == result
        || f.params
            .iter()
            .any(|(name, _)| name == outcome || name == result)
    {
        return Err("a Unit observer must return void and preserve its captured bindings".into());
    }
    let Res::Compute { op } = project.resolutions[wait.id as usize] else {
        return Err("missing checked Unit await".into());
    };
    let Inputs::AwaitUnit(operand) = op.bind(wait)? else {
        return Err("await the captured Task, not a status or Join result".into());
    };
    let plan =
        MatchPlan::checked(matched, &project.resolutions).ok_or("missing Unit outcome match")?;
    if !local(project, plan.subject, outcome)
        || !matches!(&project.types[wait.id as usize], Type::PayloadEnum(key) if key == TaskOutcomeCase::UNIT_KEY)
    {
        return Err("match this Unit delivery directly".into());
    }

    let int = Type::Int(IntTy::I64);
    let (channel, owner, observe) = match (f.params.as_slice(), tail) {
        ([(_,Type::Task),(channel,Type::Channel(ty))],Stmt::Expr(call))
            if **ty == I32 && project.types[matched.id as usize] == I32 => (channel,None,call),
        ([(_,Type::Task),(channel,Type::Channel(ty)),(owner,Type::Arc(payload))],
            Stmt::If { cond, then_block, else_block: None, .. })
            if **ty == int && **payload == int && project.types[matched.id as usize] == Type::Bool
                && local(project,cond,result) => {
            let [Stmt::Expr(call)] = then_block.stmts.as_slice() else {
                return Err("a successful Unit observation allows one nonblocking send".into());
            };
            (channel,Some(owner),call)
        }
        _ => return Err("expected a captured Task and either a status channel or a guarded integer Arc observation".into()),
    };
    let mut mask = 0;
    for arm in plan.arms() {
        let PatternPlan::PayloadCase(case, None) = arm.pattern else {
            return Err(
                "match all three Unit TaskOutcome cases explicitly without payloads".into(),
            );
        };
        if arm.guard.is_some()
            || case.enum_key() != TaskOutcomeCase::UNIT_KEY
            || case.owner_module() != f.module
            || mask & (1 << case.ordinal()) != 0
            || if owner.is_some() {
                !matches!(arm.result.kind, ExprKind::Bool(_))
            } else {
                !scalar(project, arm.result, None, false)
            }
        {
            return Err(
                "each Unit arm must choose a literal of the observation type without a guard"
                    .into(),
            );
        }
        mask |= 1 << case.ordinal();
    }
    if mask != 0b111 {
        return Err("missing terminal Unit outcome case".into());
    }

    let send = Call::lower(observe, &project.resolutions[observe.id as usize])
        .ok_or("missing checked observation")?;
    if !matches!(send.target, CallTarget::BuiltinMethod {name: "TrySend", receiver} if local(project,receiver,channel))
    {
        return Err("a Unit observer must TrySend to its captured channel".into());
    }
    let [value] = send.arguments() else {
        return Err("expected one observed value".into());
    };
    if let Some(owner) = owner {
        let get = Call::lower(value, &project.resolutions[value.id as usize])
            .ok_or("expected the captured integer Arc value")?;
        if !matches!(get.target, CallTarget::BuiltinMethod {name:"Get",receiver} if local(project,receiver,owner))
            || !get.arguments().is_empty()
        {
            return Err(
                "the guarded channel value must be read directly from the captured Arc".into(),
            );
        }
    } else if !local(project, value, result) {
        return Err("observe the matched int32 code directly".into());
    }
    ContinuationPlan::for_unit_await(project, f, wait, operand, body.len())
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
