//! An immediate parent handle is data, never an implicit await target.
//! Establish its provenance before constructing a continuation. Only a
//! real synchronous Join may inspect it, after the independent Ready.
//! Scheduling still requires the current job and live parent identities.
#[cfg(test)]
mod tests;

use super::handoff::*;
use super::*;
use crate::ast::{BinOp, UnOp};
use crate::ir::Inputs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncAncestor {
    path: AncestorPath,
    tail: Tail,
}

/// The result of the first pass cannot authorize a call or a frame. It
/// identifies which worker input comes from its own scoped parent, even
/// when the worker itself must be rejected for awaiting that input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AncestorPath {
    driver: String,
    call: ExprId,
    root: Root,
    own: Signal,
    send: Signal,
    start: Start,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Root {
    stable: [ExprId; 2],
    create: [ExprId; 3],
    scope: String,
    launch: ExprId,
    args: [ExprId; 5],
    publish: Signal,
    handle: ExprId,
    received: Signal,
    checks: [Signal; 2],
    answer: Signal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Tail {
    delivery: Delivery,
    join: Signal,
    condition: [ExprId; 3],
    answers: [Signal; 2],
}

impl CheckedProject {
    fn ancestor(&self) -> Option<&AsyncAncestor> {
        if !self.protocols_agree() {
            return None;
        }
        self.async_ancestor.as_deref()
    }

    pub fn async_ancestor_for(&self, key: &str) -> Option<&AsyncAncestor> {
        let a = self.ancestor()?;
        [a.scope_key(), a.child_key()].contains(&key).then_some(a)
    }

    pub fn async_ancestor_site(&self, id: ExprId) -> Option<&AsyncAncestor> {
        let a = self.ancestor()?;
        a.sites().contains(&id).then_some(a)
    }
}

impl AsyncAncestor {
    pub fn driver_key(&self) -> &str {
        &self.path.driver
    }
    pub fn driver_call(&self) -> ExprId {
        self.path.call
    }
    pub fn scope_key(&self) -> &str {
        &self.path.root.scope
    }
    pub fn child_key(&self) -> &str {
        &self.path.start.key
    }
    pub fn launch(&self) -> ExprId {
        self.path.root.launch
    }
    pub fn worker_ref(&self) -> ExprId {
        self.path.root.args[0]
    }
    pub fn self_send(&self) -> ExprId {
        self.path.root.publish.id
    }
    pub fn self_receive(&self) -> ExprId {
        self.path.own.id
    }
    pub fn send(&self) -> ExprId {
        self.path.send.id
    }
    pub fn start(&self) -> ExprId {
        self.path.start.id
    }
    pub fn receive(&self) -> ExprId {
        self.path.root.received.id
    }
    pub fn await_id(&self) -> ExprId {
        self.tail.delivery.site.await_id
    }
    pub fn operand(&self) -> ExprId {
        self.tail.delivery.site.operand
    }
    pub fn join(&self) -> ExprId {
        self.tail.join.id
    }
    pub fn join_receiver(&self) -> ExprId {
        self.tail.join.channel
    }
    pub fn answer_receive(&self) -> ExprId {
        self.path.root.answer.id
    }

    pub fn matches_delivery(&self, send: ExprId, receiver: ExprId, start: ExprId) -> bool {
        (send, receiver, start) == (self.send(), self.path.send.channel, self.start())
    }

    pub(super) fn sites(&self) -> [ExprId; 8] {
        [
            self.launch(),
            self.self_send(),
            self.self_receive(),
            self.send(),
            self.start(),
            self.receive(),
            self.join(),
            self.answer_receive(),
        ]
    }

    pub(super) fn source_matches(&self, p: &CheckedProject) -> bool {
        let Some(worker) = p.functions.get(self.child_key()) else {
            return false;
        };
        AncestorPath::prove(p).as_ref() == Some(&self.path)
            && Tail::prove(p, worker).as_ref() == Some(&self.tail)
    }

    pub fn matches(&self, p: &CheckedProject) -> bool {
        let Some(worker) = p.functions.get(self.child_key()) else {
            return false;
        };
        let Some(plan) = p.continuation(self.child_key()) else {
            return false;
        };
        TYPED_ASYNC_ENABLED
            && p.ancestor() == Some(self)
            && p.composition_matches()
            && self.source_matches(p)
            && p.functions
                .get(self.driver_key())
                .is_some_and(|f| p.is_async_driver_call(self.driver_call(), f.module, &f.name))
            && self.tail.delivery.site.matches(p, worker, plan)
    }

    /// Claim just this inline publication shape, never the bare nested
    /// start or a root two-site observer that shares its parameter types.
    pub(crate) fn prepare(
        p: &CheckedProject,
        starts: &mut BTreeMap<ExprId, Span>,
    ) -> Result<Option<AncestorPath>, Vec<Diagnostic>> {
        let Some((&id, &span)) = starts.iter().find(|(id, _)| {
            p.async_start(**id)
                .and_then(|s| p.functions.get(&s.target))
                .is_some_and(|f| {
                    matches!(
                        f.params.as_slice(),
                        [(_, Type::Task), (_, Type::Task), (_, Type::Channel(_))]
                    )
                })
        }) else {
            return Ok(None);
        };
        let path = AncestorPath::prove(p)
            .filter(|a| a.start.id == id && composition::ancestor_obligations(p, starts, id))
            .ok_or_else(|| invalid(p, span))?;
        if let Some(wait) = path.cycle(p) {
            return Err(vec![Diagnostic::error_code(
                Some(p.modules[p.entry].source.clone()),
                wait,
                "E_ASYNC_ANCESTOR",
                "cannot await the owning ancestor: the scope must drain this child before it can finish",
            )]);
        }
        starts.remove(&id);
        Ok(Some(path))
    }
}

fn invalid(p: &CheckedProject, span: Span) -> Vec<Diagnostic> {
    vec![Diagnostic::error_code(
        Some(p.modules[p.entry].source.clone()),
        span,
        "E_ASYNC_UNPROVEN",
        "a scoped ancestor needs exclusive self and observer channels, one independent Ready and an explicit synchronous Join of its owner",
    )]
}

impl AncestorPath {
    fn prove(p: &CheckedProject) -> Option<Self> {
        let (driver, call) = driver_entry(p, Driver::Ancestor)?;
        let root = checked_body(p, p.functions.get(&driver)?, false, &[], |ops| {
            Root::prove(p, ops)
        })?;
        let scope = p.functions.get(&root.scope)?;
        let captures = [Type::Task, transport(), transport(), signal_type()];
        let (own, send, start) = checked_body(p, scope, false, &captures, |ops| {
            let [input, publish] = ops else { return None };
            let (name, own) = receive_task(p, input, &scope.params[1].0)?;
            if scope.params.iter().any(|(param, _)| param == name) {
                return None;
            }
            let (send, child) = send_task(p, publish, &scope.params[2].0)?;
            let forwarded = [
                scope.params[0].clone(),
                (name.to_owned(), Type::Task),
                scope.params[3].clone(),
            ];
            Some((own, send, Start::prove(p, child, &forwarded)?))
        })?;
        let worker = p.functions.get(&start.key)?;
        if !worker.is_async
            || worker.is_pub
            || worker.is_extern
            || worker.ret != Type::Void
            || !worker.mutable_params.is_empty()
            || !worker.take_params.is_empty()
            || worker.module != p.entry
            || !matches!(worker.params.as_slice(), [(_, Type::Task), (_, Type::Task), (_, ty)] if *ty == signal_type())
            || !exclusive_entries(
                p,
                &[
                    (&driver, call),
                    (&root.scope, root.args[0]),
                    (&start.key, start.id),
                ],
            )
        {
            return None;
        }
        Some(Self {
            driver,
            call,
            root,
            own,
            send,
            start,
        })
    }

    /// A checked, direct local is essential. A matching name in another
    /// worker, alias, method call or shadowed region is not ancestry.
    fn cycle(&self, p: &CheckedProject) -> Option<Span> {
        let worker = p.functions.get(&self.start.key)?;
        let owner = &worker.params.get(1)?.0;
        for stmt in &worker.body.as_ref()?.stmts {
            let Stmt::Let { name, init, .. } = stmt else {
                break;
            };
            if let Some(Res::Compute { op }) = p.resolutions.get(init.id as usize) {
                if let Ok(Inputs::AwaitUnit(task)) = op.bind(init) {
                    if local_name(p, task, &Type::Task) == Some(owner.as_str()) {
                        return Some(init.span);
                    }
                }
            }
            if name == owner {
                break;
            }
        }
        None
    }

    pub(crate) fn finish(self, p: &mut CheckedProject) -> Result<(), Vec<Diagnostic>> {
        let worker = &p.functions[&self.start.key];
        let tail = Tail::prove(p, worker).ok_or_else(|| invalid(p, worker.span))?;
        let a = AsyncAncestor { path: self, tail };
        let ids = a.sites();
        if ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id)) {
            return Err(invalid(p, worker.span));
        }
        p.async_ancestor = Some(Box::new(a));
        Ok(())
    }
}

impl Root {
    fn prove(p: &CheckedProject, ops: &[Instruction]) -> Option<Self> {
        let steps: Vec<_> = ops.iter().filter(|op| !literal_print(p, op)).collect();
        let [done, join, a, b, c, submit, route, observe, check_scope, check_child, answer] =
            steps.as_slice()
        else {
            return None;
        };
        let (ready, stable) = stable_task(p, done, join)?;
        let (selves, x) = create_channel(p, a, &transport(), 1)?;
        let (children, y) = create_channel(p, b, &transport(), 1)?;
        let (out, z) = create_channel(p, c, &signal_type(), 1)?;
        let (owner, launch) = binding(submit)?;
        let [reference, first, back, handoff, sink] = builtin(p, launch, "Task.LaunchScoped")?
        else {
            return None;
        };
        if local_name(p, first, &Type::Task)? != ready
            || local_name(p, back, &transport())? != selves
            || local_name(p, handoff, &transport())? != children
            || local_name(p, sink, &signal_type())? != out
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let scope = callback(p, reference)?;
        let (publish, handle) = send_task(p, route, selves)?;
        let (child, received) = receive_task(p, observe, children)?;
        let names = [ready, selves, children, out, owner, child];
        if names
            .iter()
            .enumerate()
            .any(|(i, n)| names[..i].contains(n))
            || local_name(p, handle, &Type::Task)? != owner
        {
            return None;
        }
        let checks = [
            task_assertion(p, check_scope, owner, "Join", true)?,
            task_assertion(p, check_child, child, "Join", true)?,
        ];
        let answer = receive(p, assertion(p, answer, "AssertEq")?, out)?;
        Some(Self {
            stable,
            create: [x, y, z],
            scope: scope.key.clone(),
            launch: launch.id,
            args: [reference.id, first.id, back.id, handoff.id, sink.id],
            publish,
            handle: handle.id,
            received,
            checks,
            answer,
        })
    }
}

impl Tail {
    fn prove(p: &CheckedProject, worker: &FnDef) -> Option<Self> {
        checked_body(
            p,
            worker,
            true,
            &[Type::Task, Type::Task, signal_type()],
            |ops| {
                let [wait, projected, sync, branch] = ops else {
                    return None;
                };
                let (name, join) = binding(sync)?;
                let (receiver, []) = method(p, join, "Join")? else {
                    return None;
                };
                let Statement::Branch {
                    condition,
                    if_true,
                    if_false: Some(if_false),
                } = &branch.op
                else {
                    return None;
                };
                let Res::Compute { op } = p.resolutions.get(condition.id as usize)? else {
                    return None;
                };
                let Inputs::StopOn(false, success, rhs) = op.bind(condition).ok()? else {
                    return None;
                };
                let Res::Compute { op } = p.resolutions.get(rhs.id as usize)? else {
                    return None;
                };
                let Inputs::Unary(UnOp::Not, joined) = op.bind(rhs).ok()? else {
                    return None;
                };
                let delivery = ready_delivery(p, worker, wait, projected, success)?;
                if local_name(p, receiver, &Type::Task)? != worker.params[1].0.as_str()
                    || p.types.get(join.id as usize) != Some(&Type::Bool)
                    || worker.params.iter().any(|(param, _)| param == name)
                    || [binding(wait)?.0, binding(projected)?.0].contains(&name)
                    || !matches!(condition.kind, ExprKind::Binary { op: BinOp::And, .. })
                    || !matches!(rhs.kind, ExprKind::Unary { op: UnOp::Not, .. })
                    || local_name(p, joined, &Type::Bool)? != name
                {
                    return None;
                }
                let [yes] = &if_true.instructions[..] else {
                    return None;
                };
                let [no] = &if_false.instructions[..] else {
                    return None;
                };
                let out = &worker.params[2].0;
                let success = send_one(p, evaluate(yes)?, "TrySend", out)?;
                let fallback = evaluate(no)?;
                let (sink, [zero]) = method(p, fallback, "TrySend")? else {
                    return None;
                };
                if local_name(p, sink, &signal_type())? != out
                    || !matches!(zero.kind, ExprKind::Int(0))
                    || !matches!(p.resolutions.get(zero.id as usize), Some(Res::None))
                {
                    return None;
                }
                Some(Self {
                    delivery,
                    join: Signal {
                        id: join.id,
                        channel: receiver.id,
                    },
                    condition: [condition.id, rhs.id, joined.id],
                    answers: [
                        success,
                        Signal {
                            id: fallback.id,
                            channel: sink.id,
                        },
                    ],
                })
            },
        )
    }
}
