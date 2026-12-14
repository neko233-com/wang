//! One or two serial children. Resolve each use against lexical identity
//! before allocating storage for the cuts between synchronous segments.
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
    Root {
        ordinal: usize,
        init: ExprId,
        segment: usize,
    },
    Payload(ExprId),
    Nested(ExprId),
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
    ArgumentChoice,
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
    // 0 = prefix, 1 = first resume, 2 = final resume (if present).
    segment: usize,
    // Union actual reads across lexical arms in definition order per cut.
    live: [BTreeMap<usize, ChildLive>; 2],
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

struct Start<'a> {
    argument: &'a Expr,
    target: String,
    choice: Option<MatchPlan<'a>>,
}

// A decision about the *value*, never about which producer to launch or
// whether to suspend. The nominal outcome matches and the boolean selector
// have disjoint plans. In particular no fallback can stand in for false.
fn boolean_argument<'a>(p: &'a CheckedProject, arg: &'a Expr) -> Option<MatchPlan<'a>> {
    let choice = MatchPlan::checked(arg, &p.resolutions)?;
    if !matches!(p.resolutions.get(arg.id as usize), Some(Res::None))
        || p.types.get(choice.subject.id as usize) != Some(&Type::Bool)
    {
        return None;
    }
    let mut covered = 0u8;
    for arm in choice.arms() {
        let PatternPlan::Constant(pattern) = arm.pattern else {
            return None;
        };
        let ExprKind::Bool(value) = &pattern.kind else {
            return None;
        };
        let bit = if *value { 1u8 } else { 2u8 };
        if covered & bit != 0
            || arm.guard.is_some()
            || p.types.get(pattern.id as usize) != Some(&Type::Bool)
            || !matches!(p.resolutions.get(pattern.id as usize), Some(Res::None))
            || p.types.get(arm.result.id as usize) != Some(&I32)
        {
            return None;
        }
        covered |= bit;
    }
    (covered == 3).then_some(choice)
}

fn start<'a>(p: &'a CheckedProject, e: &'a Expr, after_first: bool) -> Option<Start<'a>> {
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
    let choice = match &arg.kind {
        ExprKind::Ident(_) | ExprKind::Int(_) => None,
        ExprKind::Unary {
            op: UnOp::Neg,
            expr,
        } if matches!(expr.kind, ExprKind::Int(_)) => None,
        ExprKind::Match { .. } if after_first => Some(boolean_argument(p, arg)?),
        _ => return None,
    };
    Some(Start {
        argument: arg,
        target: start.target.clone(),
        choice,
    })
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

// Statement IR intentionally does not encode let mutability. Check it in
// the original tree, including arm-local shadows on untaken branches.
fn immutable_serial(items: &[Stmt]) -> Checked<()> {
    for item in items {
        match item {
            Stmt::Let {
                mutable: true,
                span,
                ..
            } => {
                return Err((*span, "serial suspension only supports immutable bindings"));
            }
            Stmt::If {
                then_block,
                else_block,
                ..
            } => {
                immutable_serial(&then_block.stmts)?;
                if let Some(other) = else_block {
                    immutable_serial(&other.stmts)?;
                }
            }
            Stmt::Block(block) => immutable_serial(&block.stmts)?,
            // Loops, writes and other transfers are rejected by the IR walk.
            _ => {}
        }
    }
    Ok(())
}

fn install_next_layout(
    first: &ChildStart,
    second: &mut ChildStart,
    mut needed: BTreeMap<usize, ChildLive>,
    at: Span,
) -> Checked<ChildEdge> {
    let mut by_slot = BTreeMap::new();
    let mut carry_mask = 0i64;
    for (slot, old) in first.live().iter().enumerate() {
        if let Some(same) = needed.remove(&old.ordinal) {
            if same != *old {
                return Err((at, "mismatched definition at serial handoff"));
            }
            by_slot.insert(slot, same);
            carry_mask |= 1i64 << slot;
        }
    }
    let mut birth_mask = 0i64;
    for new in needed.into_values() {
        if new.ordinal <= first.ordinal() {
            return Err((
                at,
                "a prefix binding cannot appear first at the second delivery",
            ));
        }
        let slot = (0..MAX_CHILD_SPILLS)
            .find(|n| !by_slot.contains_key(n))
            .ok_or((at, "serial handoff exceeds the scalar slot budget"))?;
        by_slot.insert(slot, new);
        birth_mask |= 1i64 << slot;
    }
    second.live = by_slot.into_values().collect();
    second.live_bits = carry_mask | birth_mask;
    Ok(ChildEdge {
        policy: ChildPolicy::AfterExhaustiveMatch,
        carry_mask,
        kill_mask: first.live_mask() & !carry_mask,
        birth_mask,
    })
}

impl ChildStart {
    pub(crate) fn checked_argument<'a>(&self, p: &'a CheckedProject, e: &'a Expr) -> Option<&'a Expr> {
        let call = start(p, e, self.after_first)?;
        (e.id == self.producer && call.argument.id == self.operand && call.target == self.target)
            .then_some(call.argument)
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
                    segment: 0,
                    live: Default::default(),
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
            || !plan.child_sites().any(|child| child == self)
            || p.continuation(&worker.key) != Some(plan)
            || plan.child_sites().any(|child| {
                !p.is_async_producer(&child.target) || !p.may_unwind_fallible_task(&child.target)
            })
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
                resume_sites: plan.child_sites().map(|child| child.await_id).collect(),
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
        let mut env = self.bindings(worker)?;
        let source = &worker
            .body
            .as_ref()
            .ok_or((worker.span, "missing worker body"))?
            .stmts;
        let mut starts = b
            .instructions
            .iter()
            .enumerate()
            .filter_map(|(i, instruction)| {
                matches!(&instruction.op, Statement::Bind { init, .. }
                if p.async_start(init.id).is_some())
                .then_some(i)
            });
        let first = starts
            .next()
            .ok_or((b.span, "await requires a fresh, directly bound int32 child"))?;
        let second = starts.next();
        if let Some(third) = starts.next() {
            return Err((
                b.instructions[third].span,
                "at most two serial child starts are supported",
            ));
        }
        if second.is_some() {
            immutable_serial(source)?;
        }
        for (slot, (s, i)) in source.iter().zip(&b.instructions[..first]).enumerate() {
            if !matches!(s, Stmt::Let { mutable: false, .. }) {
                return Err((
                    i.span,
                    "the pre-launch region only admits immutable scalar lets",
                ));
            }
            self.bind(i, &mut env, Some(slot), 0)?;
        }

        let end = b.instructions.len();
        let (mut child, wait) =
            self.station(worker, b, source, first, second.unwrap_or(end), &mut env)?;
        let next = second
            .map(|ordinal| self.station(worker, b, source, ordinal, end, &mut env))
            .transpose()?;
        // A prefix read in the last arm can retroactively require the same
        // definition in BOTH layouts, so neither can be finalized earlier.
        let [first_live, second_live] = self.live;
        child.live = first_live.into_values().collect();
        child.live_bits = (1i64 << child.live.len()) - 1;
        child.trace = std::sync::Arc::new(self.trace);
        let next = if let Some((mut after, observe)) = next {
            let edge = install_next_layout(&child, &mut after, second_live, observe.span)?;
            after.trace = child.trace.clone();
            Some((after, observe, edge))
        } else {
            None
        };
        ContinuationPlan::for_typed_child(child, slots, wait, next, end)
            .map_err(|_| (wait.span, "invalid delivery range"))
    }

    // The caller chooses only top-level starts. The intervening region
    // contains the immediate await, nominal match and a closed sync tail.
    fn station<'b>(
        &mut self,
        worker: &FnDef,
        body: &'b Body,
        source: &[Stmt],
        ordinal: usize,
        end: usize,
        env: &mut Locals,
    ) -> Checked<(ChildStart, &'b Expr)> {
        let p = self.project;
        let delivery = &body.instructions[ordinal..end];
        let [launch, observe, project, tail @ ..] = delivery else {
            return Err((
                delivery[0].span,
                "a child needs its immediate await and outcome match",
            ));
        };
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
        if env.contains_key(child)
            || env.contains_key(delivered)
            || env.contains_key(result)
            || child == delivered
            || result == child
            || result == delivered
        {
            return Err((
                launch.span,
                "the child, delivery and result require separate fresh names",
            ));
        }
        let Start {
            argument: arg,
            target,
            choice,
        } = start(p, call, self.segment == 1).ok_or_else(|| {
            let ExprKind::Call { args, .. } = &call.kind else {
                return (call.span, "expected a private int32 child");
            };
            match args.as_slice() {
                [arg] if matches!(arg.kind, ExprKind::Match { .. }) => (
                    arg.span,
                    "only the second child accepts an unguarded true/false int32 argument",
                ),
                _ => (call.span, "pass one checked int32 local or literal to a private child"),
            }
        })?;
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
        // This is a read in the previous synchronous region, not a read
        // after the upcoming cut. Repeated calls never re-own the leaf IDs.
        if let Some(choice) = choice {
            // Capture the union of both arms at the first cut. This walk is a
            // proof only: keep the original lazy expression as the sole PC1
            // operand; do not lower either arm to an eager temporary.
            self.record(arg)?;
            self.node(Node::ArgumentChoice);
            self.scalar(choice.subject, env, false)?;
            for arm in choice.arms() {
                let PatternPlan::Constant(pattern) = arm.pattern else {
                    return Err((arg.span, "missing checked boolean pattern"));
                };
                self.scalar(pattern, env, false)?;
                self.scalar(arm.result, env, false)?;
            }
        } else {
            self.scalar(arg, env, false)?;
        }
        if self.helpers.insert(target.clone()) {
            self.leaf(producer)?;
        }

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
        self.segment += 1;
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
            let mut lexical = env.clone();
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
        env.insert(
            result.clone(),
            Local {
                ty: I32,
                definition: Definition::Root {
                    ordinal: ordinal + 2,
                    init: matched.id,
                    segment: self.segment,
                },
                depth: 0,
            },
        );
        // Task, nominal outcome and payload names never become scalar
        // restore candidates. Only the actual projection can cross again.
        self.tail(tail, env, 0, ordinal + 3)?;
        Ok((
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
                live: Vec::new(),
                live_bits: 0,
                after_first: self.segment == 2,
                trace: Default::default(),
            },
            wait,
        ))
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
        root: Option<usize>,
        depth: usize,
    ) -> Checked<()> {
        let Statement::Bind { name, init } = &i.op else {
            return Err((i.span, "expected a scalar let binding"));
        };
        self.node(Node::Bind);
        self.node(Node::Name(name.clone()));
        // Initializers resolve in the outer environment before shadowing.
        let ty = self.scalar(init, env, self.segment != 0)?;
        if env.get(name).is_some_and(|outer| outer.depth >= depth) {
            return Err((i.span, "ambiguous local in child continuation"));
        }
        let definition = match root {
            Some(ordinal) => Definition::Root {
                ordinal,
                init: init.id,
                segment: self.segment,
            },
            None => Definition::Nested(init.id),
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

    fn tail(
        &mut self,
        items: &[Instruction],
        env: &mut Locals,
        depth: usize,
        base: usize,
    ) -> Checked<()> {
        self.node(Node::Statements(items.len()));
        for (offset, i) in items.iter().enumerate() {
            match &i.op {
                Statement::Bind { .. } => {
                    self.bind(i, env, (depth == 0).then_some(base + offset), depth)?
                }
                Statement::Evaluate(e) => {
                    self.node(Node::Evaluate);
                    self.record(e)?;
                    self.call(e, env, true)?;
                }
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    self.node(Node::Branch(if_false.is_some()));
                    if self.scalar(condition, env, true)? != Type::Bool {
                        return Err((condition.span, "expected a checked boolean branch"));
                    }
                    self.tail(&if_true.instructions, &mut env.clone(), depth + 1, 0)?;
                    if let Some(other) = if_false {
                        self.tail(&other.instructions, &mut env.clone(), depth + 1, 0)?;
                    }
                }
                Statement::Scope(inner) => {
                    self.node(Node::Scope);
                    self.tail(&inner.instructions, &mut env.clone(), depth + 1, 0)?;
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
        let Definition::Root {
            ordinal,
            init,
            segment,
        } = local.definition
        else {
            return Ok(());
        };
        // In this acyclic graph every top-level def dominates its later
        // lexical reads. This is the backward live-in union over exactly
        // those cuts between definition and use, not transitive capture.
        for (cut, live) in self
            .live
            .iter_mut()
            .enumerate()
            .take(self.segment)
            .skip(segment)
        {
            if live.contains_key(&ordinal) {
                continue;
            }
            if live.len() == MAX_CHILD_SPILLS {
                return Err((
                    e.span,
                    if cut == 0 {
                        "more than ten distinct scalar locals cross the first await"
                    } else {
                        "more than ten distinct scalar locals cross the second await"
                    },
                ));
            }
            live.insert(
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
            return Err((
                e.span,
                "a child must start at a certified top-level serial edge",
            ));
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
