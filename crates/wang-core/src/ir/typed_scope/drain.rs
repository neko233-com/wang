//! Prove a pair of starts as one *closed* ownership graph. This is
//! static edge identity, not a ticket to run a callback or resume a frame.
//! A backend still needs the current job's one-use permit and a Ready
//! delivery at exactly this PC before it can admit the nested child.
mod ancestor;
mod composition;
mod failure;
mod handoff;
mod scheduled;
mod timer;
pub use timer::AsyncTimerObserver;
mod local_deadline;
pub use local_deadline::{AsyncLocalDeadline, LocalDeadlineScope};
mod selection;
pub use ancestor::AsyncAncestor;
pub use failure::AsyncFailure;
pub use scheduled::AsyncScheduled;
pub use selection::AsyncSelectScope;

#[cfg(test)]
mod tests;

use super::*;
use crate::ir::{executable_body, Instruction, PatternPlan, ResumePc, TaskOutcomeCase, UnitAwait};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncDrain {
    root: Admission,
    composition: Option<Box<composition::Composition>>,
    parent: Start,
    delivery: Delivery,
    leaf: Start,
    announcement: Signal,
    leaf_delivery: Delivery,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Admission {
    create: [ExprId; 3],
    empty: ExprId,
    joined: ExprId,
    target: ExprId,
    target_args: [ExprId; 3],
    ready: Signal,
    scope: String,
    launch: ExprId,
    args: [ExprId; 4],
    received: Signal,
    release: Signal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Start {
    key: String,
    id: ExprId,
    args: Vec<ExprId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Delivery {
    site: UnitAwait,
    guard: ExprId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Signal {
    id: ExprId,
    channel: ExprId,
}

impl CheckedProject {
    /// Both nested protocols authorize exactly the same Ready-only
    /// parent-to-leaf edge. Their root publication modes are disjoint.
    pub(crate) fn owns_nested_worker(&self, key: &str) -> bool {
        self.async_drain_for(key)
            .is_some_and(|d| key == d.parent_key() || key == d.leaf_key())
            || self
                .async_failure_for(key)
                .is_some_and(|f| key == f.parent_key() || key == f.leaf_key())
    }

    pub(crate) fn owns_resumed_start(&self, id: ExprId, key: &str, sites: &[ExprId]) -> bool {
        let exact = |start: ExprId, child: &str, wait: ExprId| {
            id == start && key == child && sites == [wait]
        };
        self.async_drain_site(id)
            .is_some_and(|d| exact(d.leaf_start(), d.leaf_key(), d.await_id()))
            || self
                .async_failure_site(id)
                .is_some_and(|f| exact(f.leaf_start(), f.leaf_key(), f.await_id()))
    }

    pub fn async_drain_for(&self, key: &str) -> Option<&AsyncDrain> {
        if !self.protocols_agree() {
            return None;
        }
        let edge = self.async_drain.as_deref()?;
        [edge.scope_key(), edge.parent_key(), edge.leaf_key()]
            .contains(&key)
            .then_some(edge)
    }

    pub fn async_drain_site(&self, id: ExprId) -> Option<&AsyncDrain> {
        if !self.protocols_agree() {
            return None;
        }
        let d = self.async_drain.as_deref()?;
        [
            d.target_launch(),
            d.ready_receive(),
            d.launch(),
            d.parent_start(),
            d.leaf_start(),
            d.announce(),
            d.receive(),
        ]
        .contains(&id)
        .then_some(d)
    }
}

impl AsyncDrain {
    pub fn scope_key(&self) -> &str {
        &self.root.scope
    }
    pub fn parent_key(&self) -> &str {
        &self.parent.key
    }
    pub fn leaf_key(&self) -> &str {
        &self.leaf.key
    }

    pub fn target_launch(&self) -> ExprId {
        self.root.target
    }
    pub fn target_gate(&self) -> ExprId {
        self.root.target_args[2]
    }
    pub fn ready_receive(&self) -> ExprId {
        self.root.ready.id
    }
    pub fn launch(&self) -> ExprId {
        self.root.launch
    }
    pub fn worker_ref(&self) -> ExprId {
        self.root.args[0]
    }
    pub fn parent_start(&self) -> ExprId {
        self.parent.id
    }
    pub fn await_id(&self) -> ExprId {
        self.delivery.site.await_id
    }
    pub fn operand(&self) -> ExprId {
        self.delivery.site.operand
    }
    pub fn leaf_start(&self) -> ExprId {
        self.leaf.id
    }
    pub fn announce(&self) -> ExprId {
        self.announcement.id
    }
    pub fn receive(&self) -> ExprId {
        self.root.received.id
    }

    pub fn matches(&self, p: &CheckedProject) -> bool {
        TYPED_ASYNC_ENABLED
            && p.composition_matches()
            && p.async_drain.as_deref() == Some(self)
            && Self::prove(p).as_ref() == Some(self)
            && [self.parent_key(), self.leaf_key()].into_iter().all(|key| {
                let Some(plan) = p.continuation(key) else {
                    return false;
                };
                let Some(worker) = p.functions.get(key) else {
                    return false;
                };
                plan.unit_await
                    .as_ref()
                    .is_some_and(|u| u.matches(p, worker, plan))
            })
    }

    fn prove(p: &CheckedProject) -> Option<Self> {
        let main = p.functions.get(&p.main_key()?)?;
        let (root, composition) =
            checked_body(p, main, false, &[], |ops| composition::admission(p, ops))?;
        let scope = p.functions.get(&root.scope)?;
        let captures = [Type::Task, Type::Task, signal_type()];
        let parent = checked_body(p, scope, false, &captures, |ops| {
            let [call] = ops else { return None };
            Start::prove(p, evaluate(call)?, &scope.params)
        })?;
        let worker = p.functions.get(&parent.key)?;
        let (delivery, leaf, announcement) = checked_body(p, worker, true, &captures, |ops| {
            let (delivery, [child, publish]) = ready_tail(p, worker, ops)? else {
                return None;
            };
            // Only slot 1 can be forwarded; the delivered slot 0 has
            // already served its sole purpose in the current frame.
            let leaf = Start::prove(p, evaluate(child)?, &worker.params[1..2])?;
            let announcement = send_one(p, evaluate(publish)?, "TrySend", &worker.params[2].0)?;
            Some((delivery, leaf, announcement))
        })?;
        let child = p.functions.get(&leaf.key)?;
        let leaf_delivery = checked_body(p, child, true, &[Type::Task], |ops| {
            let (delivery, [effect]) = ready_tail(p, child, ops)? else {
                return None;
            };
            literal_print(p, effect).then_some(delivery)
        })?;
        let proof = Self {
            root,
            composition,
            parent,
            delivery,
            leaf,
            announcement,
            leaf_delivery,
        };
        proof.exclusive(p).then_some(proof)
    }

    fn exclusive(&self, p: &CheckedProject) -> bool {
        exclusive_entries(
            p,
            &[
                (self.scope_key(), self.worker_ref()),
                (self.parent_key(), self.parent_start()),
                (self.leaf_key(), self.leaf_start()),
            ],
        )
    }
}

/// One checked two-channel job shared by the selective handoff and
/// scheduled wait proofs. Neither protocol authorizes the other.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Job {
    id: ExprId,
    args: [ExprId; 3],
    key: String,
    body: [Signal; 2],
}

impl Job {
    // The inputs wait on independent gates. The trigger is their
    // dual: it first waits for fire, then releases only the selected gate.
    fn prove<'a>(
        p: &CheckedProject,
        op: &'a Instruction,
        a: &str,
        b: &str,
        trigger: bool,
    ) -> Option<(&'a str, Self)> {
        let (name, launch) = binding(op)?;
        let [reference, first, second] = builtin(p, launch, "Task.Launch")? else {
            return None;
        };
        if local_name(p, first, &signal_type())? != a
            || local_name(p, second, &signal_type())? != b
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let f = callback(p, reference)?;
        let body = checked_body(p, f, false, &[signal_type(), signal_type()], |body| {
            let [x, y] = body else { return None };
            let one = &f.params[0].0;
            let two = &f.params[1].0;
            if trigger {
                Some([
                    receive(p, evaluate(x)?, one)?,
                    send_one(p, evaluate(y)?, "Send", two)?,
                ])
            } else {
                Some([
                    send_one(p, evaluate(x)?, "Send", one)?,
                    receive(p, evaluate(y)?, two)?,
                ])
            }
        })?;
        Some((
            name,
            Self {
                id: launch.id,
                args: [reference.id, first.id, second.id],
                key: f.key.clone(),
                body,
            },
        ))
    }
}

/// A resolution anywhere counts, including an unused helper, a callback,
/// code after a return or a second launch in a different region.
fn exclusive_entries(p: &CheckedProject, permitted: &[(&str, ExprId)]) -> bool {
    if permitted
        .iter()
        .enumerate()
        .any(|(i, (key, id))| permitted[..i].iter().any(|(k, n)| k == key || n == id))
    {
        return false;
    }
    for (index, res) in p.resolutions.iter().enumerate() {
        let (module, name) = match res {
            Res::Fn { module, name, .. }
            | Res::FnRef { module, name }
            | Res::Extension { module, name }
            | Res::ReadWindow {
                module,
                reader: name,
            } => (*module, name),
            _ => continue,
        };
        if module == p.entry
            && (name == "main"
                || permitted.iter().any(|&(key, id)| {
                    p.functions.get(key).is_some_and(|f| &f.name == name) && id != index as ExprId
                }))
        {
            return false;
        }
    }
    true
}

fn signal_type() -> Type {
    Type::Channel(Box::new(Type::Int(IntTy::I64)))
}

/// Proofs read the same checked instructions as both backends. Also
/// re-lower the small source region to reject a stale cache, including
/// altered operands at the same call ID. Mutability is source-only.
fn checked_body<T: PartialEq>(
    p: &CheckedProject,
    f: &FnDef,
    asynchronous: bool,
    params: &[Type],
    prove: impl Fn(&[Instruction]) -> Option<T>,
) -> Option<T> {
    fn immutable(block: &Block) -> bool {
        block.stmts.iter().all(|stmt| match stmt {
            Stmt::Let { mutable: false, .. } | Stmt::Expr(_) => true,
            Stmt::If {
                then_block,
                else_block,
                ..
            } => immutable(then_block) && else_block.as_ref().is_none_or(immutable),
            _ => false,
        })
    }
    checked_body_where(p, f, asynchronous, params, immutable, prove)
}

fn checked_body_where<T: PartialEq>(
    p: &CheckedProject,
    f: &FnDef,
    asynchronous: bool,
    params: &[Type],
    valid_source: impl Fn(&Block) -> bool,
    prove: impl Fn(&[Instruction]) -> Option<T>,
) -> Option<T> {
    let source = f.body.as_ref()?;
    if f.module != p.entry
        || f.key != format!("m{}::{}", p.entry, f.name)
        || f.is_pub
        || f.is_extern
        || f.is_async != asynchronous
        || f.ret != Type::Void
        || !f.type_params.is_empty()
        || f.generic_instance.is_some()
        || !f.annotations.is_empty()
        || !f.take_params.is_empty()
        || !f.mutable_params.is_empty()
        || !f.params.iter().map(|(_, ty)| ty).eq(params.iter())
        || f.params
            .iter()
            .enumerate()
            .any(|(i, (name, _))| f.params[..i].iter().any(|(other, _)| other == name))
        || !valid_source(source)
    {
        return None;
    }
    let cached = executable_body(p, f).ok()??;
    let result = prove(&cached.instructions)?;
    let fresh = Body::lower(p, source).ok()?;
    (prove(&fresh.instructions)? == result).then_some(result)
}

fn evaluate(op: &Instruction) -> Option<&Expr> {
    match &op.op {
        Statement::Evaluate(e) => Some(e),
        _ => None,
    }
}

fn binding(op: &Instruction) -> Option<(&str, &Expr)> {
    match &op.op {
        Statement::Bind { name, init } => Some((name, init)),
        _ => None,
    }
}

fn literal_print(p: &CheckedProject, op: &Instruction) -> bool {
    evaluate(op)
        .and_then(|e| builtin(p, e, "Io.Println"))
        .is_some_and(|args| {
            matches!(args, [text] if matches!(&text.kind, ExprKind::Str(parts)
            if parts.iter().all(|s| matches!(s, StrSeg::Text(_)))))
        })
}

fn one(p: &CheckedProject, e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Int(1))
        && matches!(p.resolutions.get(e.id as usize), Some(Res::None))
}

fn send_one(p: &CheckedProject, e: &Expr, name: &str, channel: &str) -> Option<Signal> {
    let (receiver, [value]) = method(p, e, name)? else {
        return None;
    };
    (local_name(p, receiver, &signal_type())? == channel && one(p, value)).then_some(Signal {
        id: e.id,
        channel: receiver.id,
    })
}

fn receive(p: &CheckedProject, e: &Expr, channel: &str) -> Option<Signal> {
    let (receiver, []) = method(p, e, "Receive")? else {
        return None;
    };
    (local_name(p, receiver, &signal_type())? == channel).then_some(Signal {
        id: e.id,
        channel: receiver.id,
    })
}

fn assertion<'a>(p: &'a CheckedProject, op: &'a Instruction, name: &str) -> Option<&'a Expr> {
    let expr = evaluate(op)?;
    let ExprKind::Call { callee, args } = &expr.kind else {
        return None;
    };
    if !matches!(&callee.kind,ExprKind::Ident(n) if n == name)
        || !matches!(checked_call(p,expr)?.target,CallTarget::Builtin(n) if n == name)
    {
        return None;
    }
    match (name, args.as_slice()) {
        ("Assert", [test]) => Some(test),
        ("AssertEq", [actual, expected]) if one(p, expected) => Some(actual),
        _ => None,
    }
}

fn callback<'a>(p: &'a CheckedProject, reference: &Expr) -> Option<&'a FnDef> {
    let Res::FnRef { module, name } = p.resolutions.get(reference.id as usize)? else {
        return None;
    };
    if *module != p.entry
        || name == "main"
        || !matches!(&reference.kind, ExprKind::Ident(n) if n == name)
    {
        return None;
    }
    p.functions.get(&format!("m{module}::{name}"))
}

impl Start {
    fn prove(p: &CheckedProject, e: &Expr, captures: &[(String, Type)]) -> Option<Self> {
        let start = p.async_start(e.id)?;
        let Res::Fn {
            module,
            name,
            is_extern: false,
            dll: None,
            take_params,
            mutable_params,
        } = p.resolutions.get(e.id as usize)?
        else {
            return None;
        };
        let ExprKind::Call { callee, args } = &e.kind else {
            return None;
        };
        if *module != p.entry
            || !take_params.is_empty()
            || !mutable_params.is_empty()
            || start.result != AsyncOutput::Unit
            || start.target != format!("m{module}::{name}")
            || p.types.get(e.id as usize) != Some(&Type::Task)
            || !matches!(&callee.kind, ExprKind::Ident(n) if n == name)
            || !args
                .iter()
                .zip(captures)
                .all(|(arg, (slot, ty))| local_name(p, arg, ty) == Some(slot.as_str()))
            || args.len() != captures.len()
        {
            return None;
        }
        Some(Self {
            key: start.target.clone(),
            id: e.id,
            args: args.iter().map(|a| a.id).collect(),
        })
    }
}

/// A Boolean projection is not enough. Only the *Ready* arm can take
/// this edge, and the immediately following branch must test that exact
/// local. Terminal failures, cancellation and protocol errors cannot.
fn ready_tail<'a>(
    p: &CheckedProject,
    worker: &FnDef,
    ops: &'a [Instruction],
) -> Option<(Delivery, &'a [Instruction])> {
    let [wait, projected, branch] = ops else {
        return None;
    };
    let Statement::Branch {
        condition,
        if_true,
        if_false: None,
    } = &branch.op
    else {
        return None;
    };
    Some((
        ready_delivery(p, worker, wait, projected, condition)?,
        &if_true.instructions,
    ))
}

/// Verify the exact nominal projection, not merely a compatible bool.
fn ready_delivery(
    p: &CheckedProject,
    worker: &FnDef,
    wait: &Instruction,
    projected: &Instruction,
    condition: &Expr,
) -> Option<Delivery> {
    if !p.continuation(&worker.key)?.requires_nested_drain() {
        return None;
    }
    ready_projection(p, worker, wait, projected, condition)
}

// Only the nominal await and Boolean projection are common. The caller
// must first prove either the nested role or the retained-owner role.
fn ready_projection(
    p: &CheckedProject,
    worker: &FnDef,
    wait: &Instruction,
    projected: &Instruction,
    condition: &Expr,
) -> Option<Delivery> {
    let plan = p.continuation(&worker.key)?;
    let site = plan.unit_site(ResumePc::FIRST)?;
    if !matches!(plan.sites.as_slice(), [s] if s.pc == ResumePc::FIRST && s.task_slot == 0) {
        return None;
    }
    let (outcome, suspended) = binding(wait)?;
    let (result, matched) = binding(projected)?;
    let ExprKind::Await(task) = &suspended.kind else {
        return None;
    };
    let proof = UnitAwait::terminal_match(p, worker.module, matched)?;
    if !plan.spills.is_empty()
        || suspended.id != site.await_id
        || task.id != site.operand
        || site.binding != worker.params[0].0
        || local_name(p, task, &Type::Task)? != site.binding.as_str()
        || matched.id != site.match_id
        || proof.subject.id != site.subject_id
        || !matches!(&proof.subject.kind, ExprKind::Ident(n) if n == outcome)
        || !matches!(
            p.resolutions.get(proof.subject.id as usize),
            Some(Res::None)
        )
        || p.types.get(matched.id as usize) != Some(&Type::Bool)
        || local_name(p, condition, &Type::Bool)? != result
    {
        return None;
    }
    let ready = TaskOutcomeCase::Ready.unit_descriptor(worker.module);
    for arm in proof.arms() {
        let PatternPlan::PayloadCase(case, None) = arm.pattern else {
            return None;
        };
        if !matches!(arm.result.kind, ExprKind::Bool(v) if v == (case == &ready)) {
            return None;
        }
    }
    Some(Delivery {
        site: site.clone(),
        guard: condition.id,
    })
}

fn create_channel<'a>(
    p: &CheckedProject,
    op: &'a Instruction,
    ty: &Type,
    capacity: i64,
) -> Option<(&'a str, ExprId)> {
    let (name, create) = binding(op)?;
    let [size] = builtin(p, create, "Channel.Create")? else {
        return None;
    };
    (matches!(size.kind, ExprKind::Int(n) if n == capacity)
        && matches!(p.resolutions.get(size.id as usize), Some(Res::None))
        && p.types.get(create.id as usize) == Some(ty))
    .then_some((name, create.id))
}

struct Prerequisites<'a> {
    started: &'a str,
    target_name: &'a str,
    empty: ExprId,
    joined: ExprId,
    target: ExprId,
    target_args: [ExprId; 3],
    ready: Signal,
}

// The completed first operand and the independent gated target are
// proved identically for a status announcement and observer publication.
fn prerequisites<'a>(
    p: &CheckedProject,
    ready: &str,
    gate: &str,
    [done, join, waiting, ready_assert]: [&'a Instruction; 4],
) -> Option<Prerequisites<'a>> {
    let (started, [empty, joined]) = handoff::stable_task(p, done, join)?;
    let (target, gated) = binding(waiting)?;
    let [gated_ref, source, block] = builtin(p, gated, "Task.Launch")? else {
        return None;
    };
    let names = [ready, gate, started, target];
    if names
        .iter()
        .enumerate()
        .any(|(i, name)| names[..i].contains(name))
        || local_name(p, source, &signal_type())? != ready
        || local_name(p, block, &signal_type())? != gate
        || p.types.get(gated.id as usize) != Some(&Type::Task)
    {
        return None;
    }
    let waiter = callback(p, gated_ref)?;
    checked_body(p, waiter, false, &[signal_type(), signal_type()], |ops| {
        let [send, wait] = ops else { return None };
        let publish = send_one(p, evaluate(send)?, "Send", &waiter.params[0].0)?;
        let pending = receive(p, evaluate(wait)?, &waiter.params[1].0)?;
        Some((publish, pending))
    })?;
    let ready = receive(p, assertion(p, ready_assert, "AssertEq")?, ready)?;

    Some(Prerequisites {
        started,
        target_name: target,
        empty,
        joined,
        target: gated.id,
        target_args: [gated_ref.id, source.id, block.id],
        ready,
    })
}

impl Admission {
    /// Treat all three channels as linear capabilities. The complete
    /// straight-line protocol excludes aliases, rebinds, extra receives,
    /// closure, detached work and failure paths that could strand a waiter.
    /// Only literal trace output may interleave the protocol instructions.
    fn prove(p: &CheckedProject, ops: &[Instruction]) -> Option<Self> {
        let protocol: Vec<_> = ops.iter().filter(|op| !literal_print(p, op)).collect();
        let [a, b, c, done, join, waiting, ready_assert, scoped, observed, release] =
            protocol.as_slice()
        else {
            return None;
        };
        let (ready, r) = create_channel(p, a, &signal_type(), 1)?;
        let (gate, g) = create_channel(p, b, &signal_type(), 1)?;
        let (announced, a) = create_channel(p, c, &signal_type(), 1)?;
        let inputs = prerequisites(p, ready, gate, [done, join, waiting, ready_assert])?;
        let started = inputs.started;
        let target = inputs.target_name;
        if [ready, gate, started, target].contains(&announced) {
            return None;
        }
        let launch = evaluate(scoped)?;
        let [reference, first, second, sink] = builtin(p, launch, "Task.LaunchScoped")? else {
            return None;
        };
        let scope = callback(p, reference)?;
        if local_name(p, first, &Type::Task)? != started
            || local_name(p, second, &Type::Task)? != target
            || local_name(p, sink, &signal_type())? != announced
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let received = receive(p, assertion(p, observed, "AssertEq")?, announced)?;
        let release = send_one(p, evaluate(release)?, "Send", gate)?;
        Some(Self {
            create: [r, g, a],
            empty: inputs.empty,
            joined: inputs.joined,
            target: inputs.target,
            target_args: inputs.target_args,
            ready: inputs.ready,
            scope: scope.key.clone(),
            launch: launch.id,
            args: [reference.id, first.id, second.id, sink.id],
            received,
            release,
        })
    }
}

/// Account for *all* new shapes as well as both lexical obligations.
/// A direct call in main, an old two-site observer or an eight-site root
/// cannot satisfy either nested edge by sharing its argument types.
pub(crate) fn check_typed_drain(
    p: &mut CheckedProject,
    starts: BTreeMap<ExprId, Span>,
) -> Result<(), Vec<Diagnostic>> {
    let roles: Vec<_> = p
        .resumable_tasks
        .iter()
        .filter(|(key, plan)| {
            plan.requires_nested_drain()
                && p.async_timer_observer_for(key).is_none()
                && !p
                    .async_ancestor_for(key)
                    .is_some_and(|a| a.child_key() == key.as_str())
        })
        .map(|(key, _)| key)
        .collect();
    let Some(span) = starts.values().next().copied().or_else(|| {
        roles
            .iter()
            .filter_map(|k| p.functions.get(*k).map(|f| f.span))
            .min_by_key(|s| s.start)
    }) else {
        return Ok(());
    };
    let invalid = || {
        let message = "a nested Unit start requires a checked scoped callback, one Ready edge and exclusive ordered publication";
        vec![Diagnostic::error_code(
            Some(p.modules[p.entry].source.clone()),
            span,
            "E_ASYNC_UNPROVEN",
            message,
        )]
    };
    if p.async_ancestor.is_some() {
        let (drain, failure) = composition::assemble(p, &starts, &roles).ok_or_else(invalid)?;
        p.async_drain = Some(Box::new(drain));
        p.async_failure = Some(Box::new(failure));
        return Ok(());
    }
    if starts.len() != 2 || roles.len() != 2 {
        return Err(invalid());
    }
    if roles
        .iter()
        .any(|key| p.resumable_tasks[*key].slots == [ResumeSlot::Task, ResumeSlot::Task])
    {
        let proof = AsyncFailure::prove(p).ok_or_else(invalid)?;
        if !starts.contains_key(&proof.parent_start())
            || !starts.contains_key(&proof.leaf_start())
            || roles
                .iter()
                .any(|key| ![proof.parent_key(), proof.leaf_key()].contains(&key.as_str()))
        {
            return Err(invalid());
        }
        p.async_failure = Some(Box::new(proof));
        return Ok(());
    }
    let proof = AsyncDrain::prove(p).ok_or_else(invalid)?;
    if !starts.contains_key(&proof.parent_start())
        || !starts.contains_key(&proof.leaf_start())
        || roles
            .iter()
            .any(|key| ![proof.parent_key(), proof.leaf_key()].contains(&key.as_str()))
    {
        return Err(invalid());
    }
    p.async_drain = Some(Box::new(proof));
    Ok(())
}
