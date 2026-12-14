//! One local child and one delivery. The single suspension splits two
//! lexical regions. Resolve each PC1 read before choosing PC0 storage.
use super::*;
use crate::ast::{BinOp, MatchPattern, Stmt, StrSeg, UnOp};
use crate::ir::{Call, CallTarget, Compute};
use crate::source::Span;
use std::collections::{BTreeMap, BTreeSet};

const I32: Type = Type::Int(IntTy::I32);
type Checked<T> = Result<T, (Span, &'static str)>;
type Locals = BTreeMap<String, Local>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Definition {
    Parameter(usize),
    Prefix { ordinal: usize, init: ExprId },
    Payload(ExprId),
    Resumed(ExprId),
}

#[derive(Clone)]
struct Local {
    ty: Type,
    definition: Definition,
    depth: usize,
}

// The statement cache can survive a clone of a checked project. Two
// independently legal programs cannot lend one another a continuation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Trace(Vec<Node>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Node {
    Expr(ExprId),
    Name(String),
    Read(Definition, Type),
    Number(i64),
    Bool(bool),
    Op(Compute),
    Binary(BinOp),
    Statements(usize),
    Branch(bool),
    Scope,
    Bind,
    Evaluate,
    Call(String, usize),
    Case(TaskOutcomeCase),
}

struct Flow<'a> {
    project: &'a CheckedProject,
    cached: bool,
    trace: Trace,
    ids: BTreeSet<ExprId>,
    helpers: BTreeSet<String>,
    resumed: bool,
    // Allocate in declaration order, not first use or branch-taken order.
    live: BTreeMap<usize, ChildLive>,
}

fn body<T>(
    p: &CheckedProject,
    f: &FnDef,
    cached: bool,
    inspect: impl FnOnce(&Body) -> Checked<T>,
) -> Checked<T> {
    let source = f
        .body
        .as_ref()
        .ok_or((f.span, "missing Wang function body"))?;
    let lowered;
    let b = if cached {
        executable_body(p, f)
            .map_err(|err| (err.span, "invalid cached async body"))?
            .ok_or((f.span, "missing cached async body"))?
    } else {
        lowered = Body::lower(p, source).map_err(|err| (err.span, "invalid source async body"))?;
        &lowered
    };
    if b.instructions.len() != source.stmts.len() {
        return Err((b.span, "source and checked instruction counts differ"));
    }
    inspect(b)
}

fn direct(f: &FnDef, module: usize, asynchronous: bool) -> bool {
    f.module == module
        && f.is_async == asynchronous
        && !f.is_pub
        && !f.is_extern
        && f.dll.is_none()
        && f.name != "main"
        && f.annotations.is_empty()
        && f.type_params.is_empty()
        && f.generic_instance.is_none()
        && f.take_params.is_empty()
        && f.mutable_params.is_empty()
        && f.key == format!("m{module}::{}", f.name)
}

fn start<'a>(p: &CheckedProject, e: &'a Expr) -> Option<(&'a Expr, String)> {
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    let [arg] = args.as_slice() else { return None };
    let Res::Fn {
        module,
        name,
        is_extern: false,
        dll: None,
        mutable_params,
        take_params,
    } = p.resolutions.get(e.id as usize)?
    else {
        return None;
    };
    let start = p.async_start(e.id)?;
    if !matches!(&callee.kind,ExprKind::Ident(n) if n==name)
        || !mutable_params.is_empty()
        || !take_params.is_empty()
        || *module != p.entry
        || start.result != AsyncOutput::Int32
        || start.target != format!("m{module}::{name}")
        || p.types.get(e.id as usize) != Some(&Type::Task)
        || p.types.get(arg.id as usize) != Some(&I32)
    {
        return None;
    }
    match &arg.kind {
        ExprKind::Ident(_) | ExprKind::Int(_) => {}
        ExprKind::Unary {
            op: UnOp::Neg,
            expr,
        } if matches!(expr.kind, ExprKind::Int(_)) => {}
        _ => return None,
    }
    Some((arg, start.target.clone()))
}

fn projection<'a>(p: &'a CheckedProject, module: usize, e: &'a Expr) -> Option<MatchPlan<'a>> {
    let plan = MatchPlan::checked(e, &p.resolutions)?;
    let ExprKind::Match { arms, .. } = &e.kind else {
        return None;
    };
    if p.types.get(e.id as usize) != Some(&I32)
        || !matches!(p.types.get(plan.subject.id as usize),Some(Type::PayloadEnum(k)) if k==TaskOutcomeCase::KEY)
        || !matches!(p.resolutions.get(plan.subject.id as usize), Some(Res::None))
        || !matches!(&plan.subject.kind, ExprKind::Ident(_))
    {
        return None;
    }
    let mut mask = 0u8;
    for (raw, arm) in arms.iter().zip(plan.arms()) {
        let PatternPlan::PayloadCase(case, binding) = arm.pattern else {
            return None;
        };
        let role = *TaskOutcomeCase::ALL.get(case.ordinal() as usize)?;
        let bit = 1u8 << case.ordinal();
        if arm.guard.is_some() || mask & bit != 0 || case != &role.descriptor(module) {
            return None;
        }
        let MatchPattern::Constant(pattern) = &raw.pattern else {
            return None;
        };
        let ExprKind::Call { callee, args } = &pattern.kind else {
            return None;
        };
        let ExprKind::Field { base, name } = &callee.kind else {
            return None;
        };
        if name != role.name() || !matches!(&base.kind,ExprKind::Ident(n) if n=="TaskOutcome") {
            return None;
        }
        match (role, args.as_slice()) {
            (TaskOutcomeCase::Ready, [arg])
                if matches!(&arg.kind,ExprKind::Ident(n)
                if binding== (n!="_").then_some(n.as_str())) => {}
            (TaskOutcomeCase::Cancelled | TaskOutcomeCase::Failed, []) if binding.is_none() => {}
            _ => return None,
        }
        mask |= bit;
    }
    (mask == 0b111).then_some(plan)
}

impl ChildStart {
    pub(crate) fn checked_argument<'a>(&self, p: &CheckedProject, e: &'a Expr) -> Option<&'a Expr> {
        let (arg, target) = start(p, e)?;
        (e.id == self.producer && arg.id == self.operand && target == self.target).then_some(arg)
    }

    pub(crate) fn matches_projection(&self, p: &CheckedProject, module: usize, e: &Expr) -> bool {
        e.id == self.match_id
            && projection(p, module, e).is_some_and(|m| m.subject.id == self.subject_id)
    }

    pub(crate) fn prove(p: &CheckedProject, worker: &FnDef) -> Checked<ContinuationPlan> {
        let derive = |cached| {
            body(p, worker, cached, |b| {
                Flow {
                    project: p,
                    cached,
                    trace: Trace::default(),
                    ids: BTreeSet::new(),
                    helpers: BTreeSet::new(),
                    resumed: false,
                    live: BTreeMap::new(),
                }
                .derive(worker, b)
            })
        };
        let source = derive(false)?;
        if derive(true)? != source {
            return Err((
                worker.span,
                "cached child dataflow differs from checked source",
            ));
        }
        Ok(source)
    }

    pub fn matches(&self, p: &CheckedProject, worker: &FnDef, plan: &ContinuationPlan) -> bool {
        if !TYPED_ASYNC_ENABLED
            || plan.child_start.as_ref() != Some(self)
            || p.continuation(&worker.key) != Some(plan)
            || !p.is_async_producer(&self.target)
            || !p.may_unwind_fallible_task(&self.target)
            || !p.may_unwind_fallible_task(&worker.key)
            || Self::prove(p, worker).as_ref().ok() != Some(plan)
            || !p.functions.get(&worker.key).is_some_and(|canonical| {
                std::ptr::eq(canonical, worker)
                    || Self::prove(p, canonical).as_ref().ok() == Some(plan)
            })
        {
            return false;
        }
        crate::scoped_failure::check(
            p,
            vec![crate::scoped_failure::Root {
                module: worker.module,
                span: worker.span,
                target: worker.key.clone(),
                resume_sites: vec![self.await_id],
            }],
        )
        .is_ok_and(|closure| closure.iter().all(|key| p.may_unwind_fallible_task(key)))
    }
}

impl Flow<'_> {
    fn node(&mut self, n: Node) {
        self.trace.0.push(n)
    }
    fn record(&mut self, e: &Expr) -> Checked<()> {
        if !self.ids.insert(e.id)
            || self.project.types.get(e.id as usize).is_none()
            || self.project.resolutions.get(e.id as usize).is_none()
        {
            return Err((
                e.span,
                "missing or repeated checked child expression identity",
            ));
        }
        self.node(Node::Expr(e.id));
        Ok(())
    }

    fn bindings(&mut self, f: &FnDef) -> Checked<Locals> {
        self.node(Node::Name(f.key.clone()));
        let mut names = Locals::new();
        for (index, (name, ty)) in f.params.iter().enumerate() {
            self.node(Node::Name(name.clone()));
            let param = Local {
                ty: ty.clone(),
                definition: Definition::Parameter(index),
                depth: 0,
            };
            if names.insert(name.clone(), param).is_some() {
                return Err((f.span, "duplicate parameter"));
            }
        }
        Ok(names)
    }

    fn derive(mut self, worker: &FnDef, b: &Body) -> Checked<ContinuationPlan> {
        let p = self.project;
        if !TYPED_ASYNC_ENABLED || !direct(worker, p.entry, true) || worker.ret != Type::Void {
            return Err((
                worker.span,
                "expected a private Unit consumer in the entry module",
            ));
        }
        let slots = match worker.params.as_slice() {
            [(_, Type::Int(IntTy::I32))] => vec![ResumeSlot::Scalar],
            [(_, Type::Int(IntTy::I32)), (_, Type::Channel(t))] if **t == I32 => {
                vec![ResumeSlot::Scalar, ResumeSlot::Channel]
            }
            _ => {
                return Err((
                    worker.span,
                    "a consumer captures int32 and at most one Channel<int32>",
                ))
            }
        };
        let mut initial = self.bindings(worker)?;
        let source = &worker
            .body
            .as_ref()
            .ok_or((worker.span, "missing worker body"))?
            .stmts;
        let ordinal = b
            .instructions
            .iter()
            .position(
                |i| matches!(&i.op,Statement::Bind{init,..} if p.async_start(init.id).is_some()),
            )
            .ok_or((b.span, "await requires a fresh, directly bound int32 child"))?;
        let (prefix, delivery) = b.instructions.split_at(ordinal);
        let [launch, observe, project, tail @ ..] = delivery else {
            return Err((
                delivery[0].span,
                "a child needs its immediate await and outcome match",
            ));
        };
        for (slot, (s, i)) in source.iter().zip(prefix).enumerate() {
            if !matches!(s, Stmt::Let { mutable: false, .. }) {
                return Err((
                    i.span,
                    "the pre-launch region only admits immutable scalar lets",
                ));
            }
            self.bind(i, &mut initial, Some(slot), 0)?;
        }
        for (n, i) in [launch, observe, project].into_iter().enumerate() {
            if !matches!(&source[ordinal+n],Stmt::Let{mutable:false,ty,..} if n==2 || ty.is_none())
            {
                return Err((i.span,"use a fresh immutable child binding, direct await and immediate terminal match"));
            }
        }
        let (
            Statement::Bind {
                name: child,
                init: call,
            },
            Statement::Bind {
                name: delivered,
                init: wait,
            },
            Statement::Bind {
                name: result,
                init: matched,
            },
        ) = (&launch.op, &observe.op, &project.op)
        else {
            return Err((launch.span, "missing checked delivery bindings"));
        };
        if initial.contains_key(child)
            || initial.contains_key(delivered)
            || initial.contains_key(result)
            || child == delivered
            || result == child
            || result == delivered
        {
            return Err((
                launch.span,
                "the child, delivery and result require separate fresh names",
            ));
        }
        let (arg, target) = start(p, call).ok_or((
            call.span,
            "pass one checked int32 local or literal to a private child",
        ))?;
        let producer = p
            .functions
            .get(&target)
            .ok_or((call.span, "missing checked child target"))?;
        if !direct(producer, worker.module, true)
            || producer.key != target
            || producer.ret != I32
            || !matches!(producer.params.as_slice(), [(_, Type::Int(IntTy::I32))])
        {
            return Err((call.span, "expected a private int32 to int32 producer"));
        }
        self.record(call)?;
        if let ExprKind::Call { callee, .. } = &call.kind {
            self.record(callee)?;
        }
        self.scalar(arg, &initial, false)?;
        self.leaf(producer)?;

        self.record(wait)?;
        let Res::Compute { op } = &p.resolutions[wait.id as usize] else {
            return Err((wait.span, "the new child must be awaited immediately"));
        };
        let Ok(Inputs::AwaitChildI32(operand)) = op.bind(wait) else {
            return Err((wait.span, "await the newly produced child directly"));
        };
        self.record(operand)?;
        if !matches!(&p.types[wait.id as usize],Type::PayloadEnum(key) if key==TaskOutcomeCase::KEY)
            || p.types[operand.id as usize] != Type::Task
            || !matches!(&p.resolutions[operand.id as usize], Res::None)
            || !matches!(&operand.kind,ExprKind::Ident(n) if n==child)
            || Compute::lower(wait, &p.types[wait.id as usize], &p.types, &p.resolutions)
                != Some(*op)
        {
            return Err((
                operand.span,
                "expected the one newly created task, not a status or alias",
            ));
        }
        self.node(Node::Name(delivered.clone()));
        self.record(matched)?;
        let m = projection(p, worker.module, matched).ok_or((
            matched.span,
            "match all three nominal terminal cases without guards",
        ))?;
        if !matches!(&m.subject.kind,ExprKind::Ident(n) if n==delivered) {
            return Err((m.subject.span, "match the delivered child outcome directly"));
        }
        self.record(m.subject)?;
        // The task and its outcome were never ordinary locals. Prefix
        // entries are now *candidates*: only a PC1 read selects a word.
        self.resumed = true;
        let mut resumed = initial;
        let ExprKind::Match { arms, .. } = &matched.kind else {
            return Err((matched.span, "missing terminal arms"));
        };
        for (raw, arm) in arms.iter().zip(m.arms()) {
            let PatternPlan::PayloadCase(case, binding) = arm.pattern else {
                return Err((matched.span, "missing terminal descriptor"));
            };
            let MatchPattern::Constant(pattern) = &raw.pattern else {
                return Err((matched.span, "missing terminal pattern"));
            };
            self.record(pattern)?;
            if let ExprKind::Call { callee, args } = &pattern.kind {
                self.record(callee)?;
                if let ExprKind::Field { base, .. } = &callee.kind {
                    self.record(base)?;
                }
                for arg in args {
                    self.record(arg)?;
                }
            }
            self.node(Node::Case(TaskOutcomeCase::ALL[case.ordinal() as usize]));
            let mut lexical = resumed.clone();
            if let Some(name) = binding {
                self.node(Node::Name(name.to_owned()));
                let payload = Local {
                    ty: I32,
                    definition: Definition::Payload(pattern.id),
                    depth: 1,
                };
                if name == child
                    || name == delivered
                    || lexical.insert(name.to_owned(), payload).is_some()
                {
                    return Err((pattern.span, "a payload cannot shadow a visible binding"));
                }
            }
            if self.scalar(arm.result, &lexical, true)? != I32 {
                return Err((arm.result.span, "terminal projection must produce int32"));
            }
        }
        self.node(Node::Name(result.clone()));
        resumed.insert(
            result.clone(),
            Local {
                ty: I32,
                definition: Definition::Resumed(matched.id),
                depth: 0,
            },
        );
        self.tail(tail, resumed, 0)?;
        ContinuationPlan::for_typed_child(
            ChildStart {
                producer: call.id,
                target,
                binding: child.clone(),
                await_id: wait.id,
                operand: arg.id,
                ordinal,
                await_operand: operand.id,
                match_id: matched.id,
                subject_id: m.subject.id,
                live: self.live.into_values().collect(),
                trace: self.trace,
            },
            slots,
            wait,
            b.instructions.len(),
        )
        .map_err(|_| (wait.span, "invalid delivery range"))
    }

    // Both leaf kinds are closed over their own scalar parameters. A
    // synchronous helper cannot recursively start a task, allocate an owner
    // or smuggle in an unproved control path.
    fn leaf(&mut self, f: &FnDef) -> Checked<()> {
        let local = self.bindings(f)?;
        body(self.project, f, self.cached, |b| {
            let [Instruction {
                op: Statement::Return(Some(value)),
                ..
            }] = &b.instructions[..]
            else {
                return Err((b.span, "expected a scalar leaf with a single return"));
            };
            if self.scalar(value, &local, false)? != f.ret {
                return Err((value.span, "wrong scalar leaf result"));
            }
            Ok(())
        })
    }

    fn bind(
        &mut self,
        i: &Instruction,
        env: &mut Locals,
        prefix: Option<usize>,
        depth: usize,
    ) -> Checked<()> {
        let Statement::Bind { name, init } = &i.op else {
            return Err((i.span, "expected a scalar let binding"));
        };
        self.node(Node::Bind);
        self.node(Node::Name(name.clone()));
        // Initializers resolve in the outer environment before shadowing.
        let ty = self.scalar(init, env, prefix.is_none())?;
        if env.get(name).is_some_and(|outer| outer.depth >= depth) {
            return Err((i.span, "ambiguous local in child continuation"));
        }
        let definition = match prefix {
            Some(ordinal) => Definition::Prefix {
                ordinal,
                init: init.id,
            },
            None => Definition::Resumed(init.id),
        };
        env.insert(
            name.clone(),
            Local {
                ty,
                definition,
                depth,
            },
        );
        Ok(())
    }

    fn tail(&mut self, items: &[Instruction], mut env: Locals, depth: usize) -> Checked<()> {
        self.node(Node::Statements(items.len()));
        for i in items {
            match &i.op {
                Statement::Bind { .. } => self.bind(i, &mut env, None, depth)?,
                Statement::Evaluate(e) => {
                    self.node(Node::Evaluate);
                    self.record(e)?;
                    self.call(e, &env, true)?;
                }
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    self.node(Node::Branch(if_false.is_some()));
                    if self.scalar(condition, &env, true)? != Type::Bool {
                        return Err((condition.span, "expected a checked boolean branch"));
                    }
                    self.tail(&if_true.instructions, env.clone(), depth + 1)?;
                    if let Some(other) = if_false {
                        self.tail(&other.instructions, env.clone(), depth + 1)?;
                    }
                }
                Statement::Scope(inner) => {
                    self.node(Node::Scope);
                    self.tail(&inner.instructions, env.clone(), depth + 1)?;
                }
                _ => {
                    return Err((
                        i.span,
                        "unsupported control or ownership edge in the child continuation",
                    ))
                }
            }
        }
        Ok(())
    }

    fn read(&mut self, e: &Expr, name: &str, ty: &Type, env: &Locals) -> Checked<()> {
        let local = env
            .get(name)
            .filter(|local| local.ty == *ty)
            .ok_or((e.span, "unavailable or mistyped lexical local"))?;
        // record(e) already stored the use ID. Keep its actual definition
        // even for a repeated use, a helper parameter or an arm-local name.
        self.node(Node::Name(name.to_owned()));
        self.node(Node::Read(local.definition, ty.clone()));
        if !self.resumed {
            return Ok(());
        }
        let Definition::Prefix { ordinal, init } = local.definition else {
            return Ok(());
        };
        if !self.live.contains_key(&ordinal) {
            if self.live.len() == MAX_CHILD_SPILLS {
                return Err((
                    e.span,
                    "an int32 child can retain at most ten distinct scalar locals across await",
                ));
            }
            self.live.insert(
                ordinal,
                ChildLive {
                    ordinal,
                    init,
                    binding: name.to_owned(),
                    ty: ty.clone(),
                },
            );
        }
        Ok(())
    }

    fn scalar(&mut self, e: &Expr, env: &Locals, helpers: bool) -> Checked<Type> {
        self.record(e)?;
        let p = self.project;
        let ty = settle_literal(p.types[e.id as usize].clone());
        let res = &p.resolutions[e.id as usize];
        if ty != I32 && ty != Type::Bool {
            return Err((
                e.span,
                "only int32 and bool locals are available at this step",
            ));
        }
        match (&e.kind,res) {
            (ExprKind::Int(n),Res::None) if ty==I32 && i32::try_from(*n).is_ok()=>self.node(Node::Number(*n)),
            (ExprKind::Bool(v),Res::None) if ty==Type::Bool=>self.node(Node::Bool(*v)),
            (ExprKind::Ident(name),Res::None)=>{
                self.read(e,name,&ty,env)?;
            }
            (ExprKind::Unary{op,expr},Res::Compute{op:checked})=>{
                // A negated integer token is checked as a signed whole. Its
                // positive magnitude can require an int64 intermediate.
                if let (UnOp::Neg,ExprKind::Int(n))=(op,&expr.kind){
                    self.record(expr)?;
                    if ty!=I32 || n.checked_neg().and_then(|v|i32::try_from(v).ok()).is_none()
                        || !matches!(p.resolutions[expr.id as usize],Res::None)
                        || !matches!(p.types[expr.id as usize],Type::Int(IntTy::I64)){
                        return Err((expr.span,"invalid signed int32 literal"))
                    }
                    self.node(Node::Number(*n));
                }else if self.scalar(expr,env,helpers)?!=ty{
                    return Err((expr.span,"unary operand changed type"))
                }
                if !matches!(checked.bind(e),Ok(Inputs::Unary(operation,_)) if operation==*op){
                    return Err((e.span,"unary operation differs from its source"))
                }
                self.node(Node::Op(*checked));
            }
            (ExprKind::Binary{op,left,right},Res::Compute{op:checked})=>{
                self.node(Node::Binary(*op));
                self.node(Node::Op(*checked));
                let lhs=self.scalar(left,env,helpers)?;
                let rhs=self.scalar(right,env,helpers)?;
                if lhs!=rhs || Compute::lower(e,&p.types[e.id as usize],&p.types,&p.resolutions)!=Some(*checked){
                    return Err((e.span,"inconsistent checked scalar operation"))
                }
            }
            (ExprKind::Call{..},_) if helpers=>self.call(e,env,false)?,
            _=>return Err((e.span,"expected a local scalar expression, not a second start, await, alias or unproved call")),
        }
        Ok(ty)
    }

    fn call(&mut self, e: &Expr, env: &Locals, effect: bool) -> Checked<()> {
        let p = self.project;
        let ExprKind::Call { callee, args } = &e.kind else {
            return Err((e.span, "expected a synchronous call"));
        };
        let call = Call::lower(e, &p.resolutions[e.id as usize])
            .ok_or((e.span, "unresolved synchronous call"))?;
        if p.async_start(e.id).is_some() {
            return Err((e.span, "only one child may be started"));
        }
        self.record(callee)?;
        match call.target {
            CallTarget::Function {
                module,
                name,
                is_extern: false,
            } => {
                let key = format!("m{module}::{name}");
                let f = p
                    .functions
                    .get(&key)
                    .ok_or((e.span, "missing scalar helper"))?;
                if !direct(f, p.entry, false)
                    || f.key != key
                    || args.len() != f.params.len()
                    || !matches!(&callee.kind,ExprKind::Ident(n) if n==name)
                    || f.ret != p.types[e.id as usize]
                    || (f.ret != I32 && f.ret != Type::Bool)
                {
                    return Err((e.span, "expected a private synchronous scalar helper"));
                }
                self.node(Node::Call(key.clone(), args.len()));
                for (arg, (_, ty)) in args.iter().zip(&f.params) {
                    if self.scalar(arg, env, true)? != *ty {
                        return Err((arg.span, "helper argument changed type"));
                    }
                }
                if self.helpers.insert(key) {
                    self.leaf(f)?;
                }
            }
            // Admission of concrete effects remains with scoped_failure.
            // Here prove every actual argument and receiver, including
            // otherwise unreachable arms; no callback or handle arguments.
            CallTarget::Builtin(name) if effect => {
                self.node(Node::Call(name.to_owned(), args.len()));
                match &callee.kind {
                    ExprKind::Ident(n) if n == name => {}
                    ExprKind::Field { base, name: member } if matches!(&base.kind,ExprKind::Ident(n) if format!("{n}.{member}")==name) =>
                    {
                        self.record(base)?;
                    }
                    _ => return Err((callee.span, "builtin does not match its checked target")),
                }
                for arg in args {
                    if let ExprKind::Str(parts) = &arg.kind {
                        self.record(arg)?;
                        for part in parts {
                            let StrSeg::Text(text) = part else {
                                return Err((
                                    arg.span,
                                    "only literal text arguments are supported",
                                ));
                            };
                            self.node(Node::Name(text.clone()));
                        }
                    } else {
                        self.scalar(arg, env, true)?;
                    }
                }
            }
            CallTarget::BuiltinMethod { name, receiver } if effect => {
                self.node(Node::Call(name.to_owned(), args.len()));
                self.record(receiver)?;
                let ExprKind::Ident(n) = &receiver.kind else {
                    return Err((receiver.span, "use the captured channel directly"));
                };
                if !matches!(&callee.kind,ExprKind::Field{name:member,..} if member==name)
                    || !matches!(&p.types[receiver.id as usize],Type::Channel(t) if **t==I32)
                    || !matches!(p.resolutions[receiver.id as usize], Res::None)
                {
                    return Err((
                        receiver.span,
                        "only the original Channel<int32> receiver may be used",
                    ));
                }
                self.read(receiver, n, &p.types[receiver.id as usize], env)?;
                let [arg] = args.as_slice() else {
                    return Err((e.span, "expected one scalar channel operand"));
                };
                if self.scalar(arg, env, true)? != I32 {
                    return Err((arg.span, "the channel requires int32"));
                }
            }
            _ => {
                return Err((
                    e.span,
                    "dynamic, asynchronous or unproved effect in child continuation",
                ))
            }
        }
        Ok(())
    }
}
