//! One checked callback, one observer transport and one delivery. Alternative
//! launch sites do not duplicate the callback or carry runtime ownership.
//! A binding transports the observer, never the child's lifetime.
use super::{AsyncOutput, Body, Call, CallTarget, ResumeSlot, Statement, TYPED_ASYNC_ENABLED};
use crate::ast::{Block, Expr, ExprId, ExprKind, Stmt, StrSeg};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::types::{IntTy, Type};
use crate::{Diagnostic, Span};
use std::collections::BTreeMap;

mod admissions;
mod drain;
pub use admissions::ScopeLaunch;
pub(crate) use drain::check_typed_drain;
pub use drain::{AsyncAncestor, AsyncDrain, AsyncFailure, AsyncLocalDeadline, LocalDeadlineScope, AsyncScheduled, AsyncSelectScope, AsyncTimerObserver};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncScope {
    parent: String,
    child: String,
    // Parent parameter indices, not positions in the launch builtin.
    slots: [usize; 3],
    owner: Option<usize>,
    entry: admissions::Entry,
    send: ExprId,
    receiver: ExprId,
    start: ExprId,
    captures: Vec<ExprId>,
    operand: ExprId,
    binding: Option<String>,
}

impl CheckedProject {
    pub fn async_scope_parent(&self, key: &str) -> Option<&AsyncScope> {
        self.async_scopes.get(key)
    }

    pub fn async_scope_for_launch(&self, id: ExprId) -> Option<&AsyncScope> {
        self.async_scopes
            .values()
            .find(|scope| scope.launch(id).is_some())
    }

    pub fn async_scope_for_receive(&self, id: ExprId) -> Option<&AsyncScope> {
        self.async_scopes
            .values()
            .find(|scope| scope.entry.receive == id)
    }

    pub fn async_scope_for_start(&self, id: ExprId) -> Option<&AsyncScope> {
        self.async_scopes.values().find(|scope| scope.start == id)
    }

    pub fn async_scope_for_send(&self, id: ExprId) -> Option<&AsyncScope> {
        self.async_scopes.values().find(|scope| scope.send == id)
    }
}

impl AsyncScope {
    pub fn parent_key(&self) -> &str {
        &self.parent
    }
    pub fn child_key(&self) -> &str {
        &self.child
    }
    pub fn start_id(&self) -> ExprId {
        self.start
    }
    pub(crate) fn driver_key(&self) -> Option<&str> {
        self.entry.driver.as_deref()
    }
    /// Target, observer transport and effects. The optional retained owner
    /// is an additional role, not a prefix or a token operand.
    pub fn parent_slots(&self) -> [usize; 3] {
        self.slots
    }
    pub fn owner_slot(&self) -> Option<usize> {
        self.owner
    }

    pub fn launch(&self, id: ExprId) -> Option<&ScopeLaunch> {
        self.entry.launches.iter().find(|site| site.id == id)
    }

    pub fn matches_launch(&self, launch: ExprId, worker_ref: ExprId) -> bool {
        self.launch(launch)
            .is_some_and(|site| site.worker_ref() == worker_ref)
    }

    pub fn matches_send(&self, send: ExprId, receiver: ExprId, start: ExprId) -> bool {
        self.send == send && self.receiver == receiver && self.start == start
    }

    pub fn matches_delivery(
        &self,
        send: ExprId,
        receiver: ExprId,
        start: ExprId,
        operand: ExprId,
    ) -> bool {
        self.matches_send(send, receiver, start) && self.operand == operand
    }

    pub fn matches_handoff(&self, create: ExprId, launch: ExprId, receive: ExprId) -> bool {
        self.entry.create == create
            && self.launch(launch).is_some()
            && self.entry.receive == receive
    }

    /// Return the original checked expressions, not an expression to run twice.
    /// For an inline observer, operand == start and receiver is evaluated
    /// first. A bound observer is evaluated once *before* its receiver.
    pub fn handoff<'a>(&self, body: &'a Body) -> Option<(&'a Expr, &'a Expr, &'a Expr, &'a Expr)> {
        let (last, prefix) = body.instructions.split_last()?;
        let Statement::Evaluate(send) = &last.op else {
            return None;
        };
        let ExprKind::Call { callee, args } = &send.kind else {
            return None;
        };
        let ExprKind::Field {
            base: receiver,
            name,
        } = &callee.kind
        else {
            return None;
        };
        let [operand] = args.as_slice() else {
            return None;
        };
        let start = match (prefix, &self.binding) {
            ([], None) => operand,
            ([first], Some(binding)) => {
                let Statement::Bind { name, init } = &first.op else {
                    return None;
                };
                if binding != name || !matches!(&operand.kind, ExprKind::Ident(n) if n == binding) {
                    return None;
                }
                init
            }
            _ => return None,
        };
        let ExprKind::Call { args, .. } = &start.kind else {
            return None;
        };
        if name != "Send"
            || !self.matches_delivery(send.id, receiver.id, start.id, operand.id)
            || !args
                .iter()
                .map(|arg| arg.id)
                .eq(self.captures.iter().copied())
        {
            return None;
        }
        Some((send, receiver, start, operand))
    }

    /// Re-prove from resolutions and the complete source, including every
    /// incoming reference. Also reject a mismatched executable cache.
    pub fn matches(&self, project: &CheckedProject) -> bool {
        if !TYPED_ASYNC_ENABLED
            || !project.composition_matches()
            || project.async_scope_parent(&self.parent) != Some(self)
            || self
                .driver_key()
                .is_some_and(|key| !project.is_async_driver(key))
        {
            return false;
        }
        let Some(worker) = project.functions.get(&self.parent) else {
            return false;
        };
        Self::bind(project, worker).as_ref() == Some(self)
            && super::executable_body(project, worker)
                .ok()
                .flatten()
                .and_then(|body| self.handoff(body))
                .is_some()
    }

    fn bind(p: &CheckedProject, f: &FnDef) -> Option<Self> {
        if f.module != p.entry
            || f.is_pub
            || f.is_extern
            || f.is_async
            || f.ret != Type::Void
            || f.name == "main"
            || f.key != format!("m{}::{}", f.module, f.name)
            || !f.type_params.is_empty()
            || f.generic_instance.is_some()
            || !f.annotations.is_empty()
            || !f.mutable_params.is_empty()
            || !f.take_params.is_empty()
            || p.is_async_driver(&f.key)
        {
            return None;
        }
        let (Stmt::Expr(send), prefix) = f.body.as_ref()?.stmts.split_last()? else {
            return None;
        };
        let (receiver, [operand]) = method(p, send, "Send")? else {
            return None;
        };
        let (binding, start) = match prefix {
            [] => (None, operand),
            [Stmt::Let {
                name,
                mutable: false,
                ty: None,
                init,
                ..
            }] if local_name(p, operand, &Type::Task)? == name
                && operand.id != init.id
                && !f.params.iter().any(|(n, _)| n == name) =>
            {
                (Some(name.clone()), init)
            }
            _ => return None,
        };
        let offered = p.async_start(start.id)?;
        let child = p.functions.get(&offered.target)?;
        let call = checked_call(p, start)?;
        let CallTarget::Function {
            module,
            name,
            is_extern: false,
        } = call.target
        else {
            return None;
        };
        let plan = p.continuation(&child.key)?;
        let transport = Type::Channel(Box::new(Type::Task));
        let output = Type::Channel(Box::new(Type::Int(IntTy::I64)));
        if offered.result != AsyncOutput::Unit
            || module != p.entry
            || child.module != module
            || child.name != name
            || child.key != offered.target
            || plan.sites.len() != 1
            || !plan.spills.is_empty()
            || !plan.unit_await.as_ref()?.matches(p, child, plan)
            || p.types.get(start.id as usize) != Some(&Type::Task)
            || p.types.get(send.id as usize) != Some(&Type::Void)
            || !matches!(&start.kind,ExprKind::Call{callee,..} if matches!(&callee.kind,ExprKind::Ident(n) if n==name))
        {
            return None;
        }
        let parameter = |e: &Expr, ty: &Type| {
            let local = local_name(p, e, ty)?;
            f.params
                .iter()
                .position(|(name, t)| name == local && t == ty)
        };
        use ResumeSlot::{Channel, RetainedArc, Task};
        let (target, effects, owner) =
            match (plan.slots.as_slice(), call.arguments(), binding.is_some()) {
                ([Task, Channel], [target, effects], false) if child.params.get(1)?.1 == output => {
                    (target, effects, None)
                }
                ([Task, RetainedArc, Channel], [target, arc, effects], true)
                    if super::UnitAwait::scoped_owner(child) =>
                {
                    (
                        target,
                        effects,
                        Some(parameter(arc, &Type::Arc(Box::new(Type::Int(IntTy::I64))))?),
                    )
                }
                _ => return None,
            };
        let slots = [
            parameter(target, &Type::Task)?,
            parameter(receiver, &transport)?,
            parameter(effects, &output)?,
        ];
        if f.params.len() != slots.len() + usize::from(owner.is_some()) {
            return None;
        }
        let entry = admissions::Entry::prove(p, f, slots, owner)?;
        Some(Self {
            parent: f.key.clone(),
            child: child.key.clone(),
            slots,
            owner,
            entry,
            send: send.id,
            receiver: receiver.id,
            start: start.id,
            operand: operand.id,
            binding,
            captures: call.arguments().iter().map(|a| a.id).collect(),
        })
    }
}

fn checked_call<'a>(p: &'a CheckedProject, e: &'a Expr) -> Option<Call<'a>> {
    Call::lower(e, p.resolutions.get(e.id as usize)?)
}

fn builtin<'a>(p: &CheckedProject, e: &'a Expr, expected: &str) -> Option<&'a [Expr]> {
    let call = checked_call(p, e)?;
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    let ExprKind::Field { base, name } = &callee.kind else {
        return None;
    };
    let (module, method) = expected.split_once('.')?;
    (name == method
        && matches!(&base.kind,ExprKind::Ident(n) if n==module)
        && matches!(call.target, CallTarget::Builtin(n) if n==expected))
    .then_some(args.as_slice())
}

pub(super) fn method<'a>(
    p: &'a CheckedProject,
    e: &'a Expr,
    expected: &str,
) -> Option<(&'a Expr, &'a [Expr])> {
    let call = checked_call(p, e)?;
    let CallTarget::BuiltinMethod { name, receiver } = call.target else {
        return None;
    };
    (name == expected
        && matches!(&e.kind,ExprKind::Call{callee,..}
        if matches!(&callee.kind,ExprKind::Field{name,..} if name==expected)))
    .then(|| (receiver, call.arguments()))
}

pub(super) fn local_name<'a>(p: &CheckedProject, e: &'a Expr, ty: &Type) -> Option<&'a str> {
    let ExprKind::Ident(name) = &e.kind else {
        return None;
    };
    (matches!(p.resolutions.get(e.id as usize), Some(Res::None))
        && p.types.get(e.id as usize) == Some(ty))
    .then_some(name.as_str())
}

fn initializer<'a>(stmts: &'a [Stmt], local: &str) -> Option<&'a Expr> {
    stmts.iter().find_map(|stmt| match stmt {
        Stmt::Let {
            name,
            init,
            mutable: false,
            ..
        } if name == local => Some(init),
        _ => None,
    })
}

// Check the entire lexical region, not just the executable prefix. The
// transport is single-producer/single-consumer by proof, not by convention:
// reject aliases, closures, hidden expressions, extra sends and closes.
struct Exclusive<'a> {
    name: &'a str,
    allowed: &'a [ExprId],
    assigned: Option<(&'a str, [ExprId; 2])>,
}

impl Exclusive<'_> {
    fn block(&self, block: &Block) -> bool {
        block.stmts.iter().all(|stmt| match stmt {
            Stmt::Let { init, .. } | Stmt::Expr(init) | Stmt::Spawn { call: init, .. } => {
                self.expr(init)
            }
            Stmt::Assign { target, value, .. } => {
                if let (Some((local, ids)), ExprKind::Ident(name)) = (&self.assigned, &target.kind)
                {
                    if name.as_str() == *local && !ids.contains(&target.id) {
                        return false;
                    }
                }
                self.expr(target) && self.expr(value)
            }
            Stmt::Block(body) => self.block(body),
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.expr(cond)
                    && self.block(then_block)
                    && else_block.as_ref().is_none_or(|body| self.block(body))
            }
            Stmt::While { cond, body, .. } => self.expr(cond) && self.block(body),
            Stmt::For {
                start, end, body, ..
            } => self.expr(start) && self.expr(end) && self.block(body),
            Stmt::Return { value, .. } => value.as_ref().is_none_or(|e| self.expr(e)),
            Stmt::Break(_) | Stmt::Continue(_) => true,
        })
    }

    fn expr(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Ident(name) => name != self.name || self.allowed.contains(&e.id),
            ExprKind::Call { callee, args } => {
                self.expr(callee) && args.iter().all(|arg| self.expr(arg))
            }
            ExprKind::Index { base, index }
            | ExprKind::Binary {
                left: base,
                right: index,
                ..
            }
            | ExprKind::Range {
                start: base,
                end: index,
            } => self.expr(base) && self.expr(index),
            ExprKind::Unary { expr, .. }
            | ExprKind::Await(expr)
            | ExprKind::Field { base: expr, .. }
            | ExprKind::Cast { expr, .. } => self.expr(expr),
            ExprKind::Array(values) => values.iter().all(|v| self.expr(v)),
            ExprKind::StructLit { fields, .. } => fields.iter().all(|(_, v)| self.expr(v)),
            ExprKind::Str(parts) => parts
                .iter()
                .all(|part| !matches!(part,StrSeg::Expr(e) if !self.expr(e))),
            ExprKind::Match { subject, arms } => {
                self.expr(subject)
                    && arms.iter().all(|arm| {
                        let mut safe = true;
                        arm.pattern.visit(&mut |v| safe &= self.expr(v));
                        safe && arm.guard.as_ref().is_none_or(|g| self.expr(g))
                            && self.expr(&arm.result)
                    })
            }
            ExprKind::Int(_)
            | ExprKind::WideInt(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::BytesLit(_)
            | ExprKind::EnumVariant { .. } => true,
        }
    }
}

pub(crate) fn check_typed_scopes(
    p: &mut CheckedProject,
    mut starts: BTreeMap<ExprId, Span>,
) -> Result<(), Vec<Diagnostic>> {
    AsyncScheduled::claim(p, &mut starts)?;
    AsyncSelectScope::claim(p, &mut starts)?;
    if starts.is_empty() {
        return Ok(());
    }
    let mut scopes = BTreeMap::new();
    for f in p.functions.values() {
        let Some(body) = &f.body else { continue };
        let candidate = match body.stmts.as_slice() {
            [Stmt::Expr(send)] => {
                let Some((_, [start])) = method(p, send, "Send") else {
                    continue;
                };
                start
            }
            [Stmt::Let { init, .. }, Stmt::Expr(_)] => init,
            _ => continue,
        };
        if !starts.contains_key(&candidate.id) {
            continue;
        }
        if let Some(scope) = AsyncScope::bind(p, f) {
            starts.remove(&scope.start);
            scopes.insert(f.key.clone(), scope);
        }
    }
    if let Some((_, span)) = starts.first_key_value() {
        return Err(vec![Diagnostic::error_code(
            Some(p.modules[p.entry].source.clone()), *span,"E_ASYNC_UNPROVEN",
            "a scoped observer needs a certified callback, an exclusive Channel<Task>(1), and one immediately paired Receive",
        )]);
    }
    p.async_scopes = scopes;
    Ok(())
}

#[cfg(test)]
#[test]
fn unit_scope_refuses_mismatched_generations_and_tampered_resolutions() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = include_str!("../../tests/support/typed_unit_scope_race.wang.txt");
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let key = format!("m{}::parent", p.entry);
    let s = p.async_scope_parent(&key).unwrap();
    let first = &s.entry.launches[0];
    assert!(s.matches(&p));
    assert!(s.matches_launch(first.id, first.worker_ref));
    assert!(!s.matches_launch(s.start, first.worker_ref));
    assert!(!s.matches_launch(first.id, first.arguments[0]));
    assert!(s.matches_send(s.send, s.receiver, s.start));
    assert!(!s.matches_send(s.entry.receive, s.receiver, s.start));
    assert!(!s.matches_send(s.send, s.entry.destination, s.start));
    assert!(!s.matches_send(s.send, s.receiver, first.id));
    assert!(s.matches_handoff(s.entry.create, first.id, s.entry.receive));
    assert!(!s.matches_handoff(s.entry.create, first.id, s.send));

    for (id, res) in [
        (
            first.id,
            Res::Builtin {
                name: "Task.Launch".into(),
            },
        ),
        (
            first.worker_ref,
            Res::FnRef {
                module: p.entry,
                name: "release".into(),
            },
        ),
        (
            s.send,
            Res::Method {
                name: "TrySend".into(),
            },
        ),
        (s.start, Res::None),
        (
            s.entry.receive,
            Res::Method {
                name: "Recv".into(),
            },
        ),
        (
            s.entry.create,
            Res::Builtin {
                name: "Channel.Buffered".into(),
            },
        ),
        (
            s.receiver,
            Res::Global {
                module: p.entry,
                name: "channel".into(),
            },
        ),
        (
            s.captures[0],
            Res::Global {
                module: p.entry,
                name: "target".into(),
            },
        ),
    ] {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = res;
        assert!(!s.matches(&changed), "accepted wrong resolution for {id}");
    }
    let mut changed = (*p).clone();
    changed
        .resumable_tasks
        .get_mut(s.child_key())
        .unwrap()
        .sites[0]
        .task_slot = 1;
    assert!(!s.matches(&changed));
    let mut changed = (*p).clone();
    changed.async_scopes.get_mut(&key).unwrap().slots.swap(0, 1);
    assert!(!changed.async_scope_parent(&key).unwrap().matches(&changed));
}

#[cfg(test)]
#[test]
fn unit_scope_does_not_trust_stale_owner_token_assignment_or_delivery() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = include_str!("../../tests/support/typed_unit_exercise_scope.wang.txt");
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let key = format!("m{}::parent", p.entry);
    let proof = p.async_scope_parent(&key).unwrap();
    let [with, linked] = proof.entry.launches.as_slice() else {
        panic!("expected two alternatives")
    };
    for site in [with, linked] {
        assert!(proof.matches_handoff(proof.entry.create, site.id, proof.entry.receive));
        assert!(!proof.matches_handoff(proof.entry.create, site.worker_ref, proof.entry.receive));
    }
    let d = &p.functions[proof.driver_key().unwrap()];
    let created = initializer(&d.body.as_ref().unwrap().stmts, "owner").unwrap();
    let [payload] = builtin(&p, created, "Arc.New").unwrap() else {
        panic!("owner literal")
    };
    let owner = proof.owner_slot().unwrap();
    let raw = with.arguments[owner];
    let linked_use = linked.arguments[owner];
    let narrow = Type::Arc(Box::new(Type::Int(IntTy::I32)));
    let wide = Type::Arc(Box::new(Type::Int(IntTy::I64)));
    assert_eq!(p.types[created.id as usize], narrow);
    assert_eq!(p.types[raw as usize], narrow);
    assert_eq!(p.types[linked_use as usize], wide);
    assert_eq!(p.types[payload.id as usize], Type::LitInt(77));
    for (id, wrong) in [
        (raw, wide.clone()),
        (linked_use, narrow),
        (created.id, wide),
        (payload.id, Type::LitInt(78)),
    ] {
        let mut changed = (*p).clone();
        changed.types[id as usize] = wrong;
        assert!(
            !proof.matches(&changed),
            "stale owner width or literal at {id}"
        );
    }
    let mut ids = vec![
        payload.id,
        proof.operand,
        proof.captures[1],
        with.token().unwrap(),
        with.id,
        linked.id,
        with.worker_ref,
        linked.worker_ref,
        with.arguments[proof.owner_slot().unwrap()],
        linked.arguments[proof.owner_slot().unwrap()],
    ];
    for name in ["external", "out", "owner"] {
        ids.push(
            initializer(&d.body.as_ref().unwrap().stmts, name)
                .unwrap()
                .id,
        );
    }
    for id in ids {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = Res::Global {
            module: p.entry,
            name: "substitution".into(),
        };
        assert!(
            !proof.matches(&changed),
            "accepted unsafe substitution at {id}"
        );
    }
    for mutate in [
        (|s: &mut AsyncScope| s.owner = Some(2)) as fn(&mut AsyncScope),
        |s| s.operand = s.start,
        |s| s.entry.launches.swap(0, 1),
        |s| s.entry.launches[0].worker_ref = s.entry.launches[1].worker_ref,
        |s| s.binding = None,
    ] {
        let mut changed = (*p).clone();
        mutate(changed.async_scopes.get_mut(&key).unwrap());
        assert!(!changed.async_scope_parent(&key).unwrap().matches(&changed));
    }
}
