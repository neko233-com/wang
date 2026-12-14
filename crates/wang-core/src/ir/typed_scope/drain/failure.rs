//! A closed ordered pair of observer publications, not a second launcher.
//! The callback owns both tasks. Its first observer may already have left
//! the channel by the time the second is admitted; queue length does not
//! identify the next legal send or the owner of a parked child.
#[cfg(test)]
mod tests;

use super::*;
use crate::ast::UnOp;
use crate::ir::Inputs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncFailure {
    driver: String,
    call: ExprId,
    root: Root,
    sends: [Signal; 2],
    parent: Start,
    sibling: Sibling,
    delivery: Delivery,
    leaf: Start,
    leaf_delivery: Delivery,
    panic: ExprId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Root {
    create: [ExprId; 4],
    stable: [ExprId; 2],
    target: ExprId,
    target_args: [ExprId; 3],
    ready: Signal,
    scope: String,
    launch: ExprId,
    args: [ExprId; 5],
    received: [Signal; 2],
    release: [Signal; 2],
    checks: Vec<Signal>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Sibling {
    key: String,
    launch: ExprId,
    reference: ExprId,
    gate: ExprId,
    wait: Signal,
}

impl CheckedProject {
    pub fn async_failure_for(&self, key: &str) -> Option<&AsyncFailure> {
        if self.async_drain.is_some() {
            return None;
        }
        let f = self.async_failure.as_deref()?;
        [f.scope_key(), f.parent_key(), f.leaf_key(), f.sibling_key()]
            .contains(&key)
            .then_some(f)
    }

    pub fn async_failure_site(&self, id: ExprId) -> Option<&AsyncFailure> {
        if self.async_drain.is_some() {
            return None;
        }
        let f = self.async_failure.as_deref()?;
        f.sites().contains(&id).then_some(f)
    }
}

impl AsyncFailure {
    pub fn driver_key(&self) -> &str {
        &self.driver
    }
    pub fn driver_call(&self) -> ExprId {
        self.call
    }
    pub fn scope_key(&self) -> &str {
        &self.root.scope
    }
    pub fn parent_key(&self) -> &str {
        &self.parent.key
    }
    pub fn leaf_key(&self) -> &str {
        &self.leaf.key
    }
    pub fn sibling_key(&self) -> &str {
        &self.sibling.key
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
    pub fn sibling_launch(&self) -> ExprId {
        self.sibling.launch
    }
    pub fn sibling_ref(&self) -> ExprId {
        self.sibling.reference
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
    pub fn sends(&self) -> [ExprId; 2] {
        self.sends.each_ref().map(|s| s.id)
    }
    pub fn receivers(&self) -> [ExprId; 2] {
        self.sends.each_ref().map(|s| s.channel)
    }
    pub fn receives(&self) -> [ExprId; 2] {
        self.root.received.each_ref().map(|s| s.id)
    }
    pub fn release(&self) -> ExprId {
        self.root.release[0].id
    }
    pub fn sibling_release(&self) -> ExprId {
        self.root.release[1].id
    }

    pub fn matches_delivery(&self, send: ExprId, receiver: ExprId, operand: ExprId) -> bool {
        self.sends
            .iter()
            .zip([self.parent_start(), self.sibling_launch()])
            .any(|(s, expected)| (s.id, s.channel, expected) == (send, receiver, operand))
    }

    fn sites(&self) -> [ExprId; 12] {
        let [send_a, send_b] = self.sends();
        let [receive_a, receive_b] = self.receives();
        [
            self.target_launch(),
            self.ready_receive(),
            self.launch(),
            send_a,
            self.parent_start(),
            self.leaf_start(),
            send_b,
            self.sibling_launch(),
            receive_a,
            receive_b,
            self.release(),
            self.sibling_release(),
        ]
    }

    pub fn matches(&self, p: &CheckedProject) -> bool {
        TYPED_ASYNC_ENABLED
            && p.async_drain.is_none()
            && p.async_failure.as_deref() == Some(self)
            && Self::prove(p).as_ref() == Some(self)
            && p.functions
                .get(self.driver_key())
                .is_some_and(|f| p.is_async_driver_call(self.driver_call(), f.module, &f.name))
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

    pub(super) fn prove(p: &CheckedProject) -> Option<Self> {
        let entry = p.functions.get(&p.main_key()?)?;
        let (driver, call) = checked_body(p, entry, false, &[], |ops| {
            let [only] = ops else { return None };
            let e = evaluate(only)?;
            let ExprKind::Call { callee, args } = &e.kind else {
                return None;
            };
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
            if *module != p.entry
                || name == "main"
                || !args.is_empty()
                || !mutable_params.is_empty()
                || !take_params.is_empty()
                || p.types.get(e.id as usize) != Some(&Type::Void)
                || !matches!(&callee.kind,ExprKind::Ident(n) if n==name)
            {
                return None;
            }
            Some((format!("m{module}::{name}"), e.id))
        })?;
        let root = checked_body(p, p.functions.get(&driver)?, false, &[], |ops| {
            Root::prove(p, ops)
        })?;
        let scope = p.functions.get(&root.scope)?;
        let captures = [Type::Task, Type::Task, signal_type(), transport()];
        let (sends, parent, sibling) = checked_body(p, scope, false, &captures, |ops| {
            let [a, b] = ops else { return None };
            let (first, start) = send_task(p, a, &scope.params[3].0)?;
            let (second, linked) = send_task(p, b, &scope.params[3].0)?;
            let parent = Start::prove(p, start, &scope.params[..2])?;
            let [reference, gate] = builtin(p, linked, "Task.LaunchScoped")? else {
                return None;
            };
            if local_name(p, gate, &signal_type())? != scope.params[2].0.as_str() {
                return None;
            }
            let ordinary = callback(p, reference)?;
            let wait = checked_body(p, ordinary, false, &[signal_type()], |ops| {
                let [op] = ops else { return None };
                receive(p, evaluate(op)?, &ordinary.params[0].0)
            })?;
            let sibling = Sibling {
                key: ordinary.key.clone(),
                launch: linked.id,
                reference: reference.id,
                gate: gate.id,
                wait,
            };
            Some(([first, second], parent, sibling))
        })?;
        let worker = p.functions.get(&parent.key)?;
        let (delivery, leaf) = checked_body(p, worker, true, &captures[..2], |ops| {
            let (delivery, [child]) = ready_tail(p, worker, ops)? else {
                return None;
            };
            let start = Start::prove(p, evaluate(child)?, &worker.params[1..2])?;
            Some((delivery, start))
        })?;
        let child = p.functions.get(&leaf.key)?;
        let (leaf_delivery, panic) = checked_body(p, child, true, &[Type::Task], |ops| {
            let (delivery, [effect]) = ready_tail(p, child, ops)? else {
                return None;
            };
            let e = evaluate(effect)?;
            let ExprKind::Call { callee, args } = &e.kind else {
                return None;
            };
            let [text] = args.as_slice() else { return None };
            if !matches!(&callee.kind,ExprKind::Ident(name) if name=="Panic")
                || !matches!(checked_call(p, e)?.target, CallTarget::Builtin("Panic"))
                || !matches!(&text.kind,ExprKind::Str(parts) if parts.iter().all(|s|matches!(s,StrSeg::Text(_))))
            {
                return None;
            }
            Some((delivery, e.id))
        })?;
        let f = Self {
            driver,
            call,
            root,
            sends,
            parent,
            sibling,
            delivery,
            leaf,
            leaf_delivery,
            panic,
        };
        let sites = f.sites();
        if sites
            .iter()
            .enumerate()
            .any(|(i, id)| sites[..i].contains(id))
            || !exclusive_entries(
                p,
                &[
                    (f.driver_key(), f.driver_call()),
                    (f.scope_key(), f.worker_ref()),
                    (f.parent_key(), f.parent_start()),
                    (f.leaf_key(), f.leaf_start()),
                    (f.sibling_key(), f.sibling_ref()),
                ],
            )
        {
            return None;
        }
        Some(f)
    }
}

fn transport() -> Type {
    Type::Channel(Box::new(Type::Task))
}

fn send_task<'a>(
    p: &'a CheckedProject,
    op: &'a Instruction,
    channel: &str,
) -> Option<(Signal, &'a Expr)> {
    let send = evaluate(op)?;
    let (receiver, [arg]) = method(p, send, "Send")? else {
        return None;
    };
    (local_name(p, receiver, &transport())? == channel
        && p.types.get(arg.id as usize) == Some(&Type::Task)
        && p.types.get(send.id as usize) == Some(&Type::Void))
    .then_some((
        Signal {
            id: send.id,
            channel: receiver.id,
        },
        arg,
    ))
}

fn receive_task<'a>(
    p: &CheckedProject,
    op: &'a Instruction,
    channel: &str,
) -> Option<(&'a str, Signal)> {
    let (name, e) = binding(op)?;
    let (receiver, []) = method(p, e, "Receive")? else {
        return None;
    };
    (local_name(p, receiver, &transport())? == channel
        && p.types.get(e.id as usize) == Some(&Type::Task))
    .then_some((
        name,
        Signal {
            id: e.id,
            channel: receiver.id,
        },
    ))
}

fn task_assertion(
    p: &CheckedProject,
    op: &Instruction,
    owner: &str,
    expected: &str,
    positive: bool,
) -> Option<Signal> {
    let test = assertion(p, op, "Assert")?;
    let e = if positive {
        test
    } else {
        let Res::Compute { op } = p.resolutions.get(test.id as usize)? else {
            return None;
        };
        let Inputs::Unary(UnOp::Not, inner) = op.bind(test).ok()? else {
            return None;
        };
        if !matches!(test.kind, ExprKind::Unary { op: UnOp::Not, .. }) {
            return None;
        }
        inner
    };
    let (receiver, []) = method(p, e, expected)? else {
        return None;
    };
    (local_name(p, receiver, &Type::Task)? == owner
        && p.types.get(e.id as usize) == Some(&Type::Bool))
    .then_some(Signal {
        id: e.id,
        channel: receiver.id,
    })
}

impl Root {
    fn prove(p: &CheckedProject, ops: &[Instruction]) -> Option<Self> {
        // Keep trace lines harmless; do not ignore arbitrary expressions,
        // branches, inaccessible suffixes or statements between handoffs.
        let steps: Vec<_> = ops.iter().filter(|op| !literal_print(p, op)).collect();
        let [a, b, c, d, done, join, gated, observed, launch, branch, sibling, tail @ ..] =
            steps.as_slice()
        else {
            return None;
        };
        let (ready, r) = create_channel(p, a, &signal_type(), 1)?;
        let (gate, g) = create_channel(p, b, &signal_type(), 1)?;
        let (siblings, s) = create_channel(p, c, &signal_type(), 1)?;
        let (children, t) = create_channel(p, d, &transport(), 2)?;
        let inputs = prerequisites(p, ready, gate, [done, join, gated, observed])?;
        let (scope, launch) = binding(launch)?;
        let [reference, first, second, other, sink] = builtin(p, launch, "Task.LaunchScoped")?
        else {
            return None;
        };
        if local_name(p, first, &Type::Task)? != inputs.started
            || local_name(p, second, &Type::Task)? != inputs.target_name
            || local_name(p, other, &signal_type())? != siblings
            || local_name(p, sink, &transport())? != children
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let callback = callback(p, reference)?;
        let (branch, first_receive) = receive_task(p, branch, children)?;
        let (sibling, second_receive) = receive_task(p, sibling, children)?;
        let names = [
            ready,
            gate,
            siblings,
            children,
            inputs.started,
            inputs.target_name,
            scope,
            branch,
            sibling,
        ];
        if names
            .iter()
            .enumerate()
            .any(|(i, n)| names[..i].contains(n))
        {
            return None;
        }

        // Join points and assertions belong to the release protocol: no
        // wait can precede the only authorized release for its dependency.
        let mut tail = tail.iter().copied();
        let mut checks = Vec::new();
        for (task, name, positive) in [(scope, "IsDone", false), (branch, "IsDone", false)] {
            checks.push(task_assertion(p, tail.next()?, task, name, positive)?);
        }
        let open = send_one(p, evaluate(tail.next()?)?, "Send", gate)?;
        for (task, name, positive) in [
            (branch, "Join", false),
            (branch, "IsFailed", true),
            (branch, "IsCancelled", false),
            (scope, "IsDone", false),
            (sibling, "IsCancelled", false),
        ] {
            checks.push(task_assertion(p, tail.next()?, task, name, positive)?);
        }
        let finish = send_one(p, evaluate(tail.next()?)?, "Send", siblings)?;
        for (task, name, positive) in [
            (sibling, "Join", true),
            (scope, "Join", false),
            (scope, "IsFailed", true),
            (scope, "IsCancelled", false),
            (inputs.target_name, "Join", true),
        ] {
            checks.push(task_assertion(p, tail.next()?, task, name, positive)?);
        }
        if tail.next().is_some() {
            return None;
        }
        Some(Self {
            create: [r, g, s, t],
            stable: [inputs.empty, inputs.joined],
            target: inputs.target,
            target_args: inputs.target_args,
            ready: inputs.ready,
            scope: callback.key.clone(),
            launch: launch.id,
            args: [reference.id, first.id, second.id, other.id, sink.id],
            received: [first_receive, second_receive],
            release: [open, finish],
            checks,
        })
    }
}
