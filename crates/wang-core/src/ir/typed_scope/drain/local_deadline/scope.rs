//! A callback publishes just its child's observer. The timer in main
//! and the timer owned by the child share a delay, never a task identity.
use super::handoff::{receive_task, release_barrier, send_task, transport};
use super::root::{check_task, equal, pair, strong_count};
use super::*;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalDeadlineScope {
    entry: Entry,
    pub(super) start: Start,
    sent: Signal,
    operand: ExprId,
    binding: String,
    pub(super) trace: Trace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    parent: String,
    launch: ExprId,
    reference: ExprId,
    service: ExprId,
    effects: ExprId,
    report: ExprId,
    received: Signal,
}

impl LocalDeadlineScope {
    pub fn parent_key(&self) -> &str {
        &self.entry.parent
    }
    pub fn launch(&self) -> ExprId {
        self.entry.launch
    }
    pub fn worker_ref(&self) -> ExprId {
        self.entry.reference
    }
    pub fn child_start(&self) -> ExprId {
        self.start.id
    }
    pub fn send(&self) -> ExprId {
        self.sent.id
    }
    pub fn receiver(&self) -> ExprId {
        self.sent.channel
    }
    pub fn operand(&self) -> ExprId {
        self.operand
    }
    pub fn receive(&self) -> ExprId {
        self.entry.received.id
    }
    pub fn report(&self) -> ExprId {
        self.entry.report
    }
    pub fn channel(&self) -> ExprId {
        self.entry.effects
    }
    pub fn service(&self) -> ExprId {
        self.entry.service
    }

    /// The checked start precedes the receiver. Never evaluate the local
    /// Task expression as a second start or an implicit wait.
    pub fn handoff<'a>(&self, body: &'a Body) -> Option<(&'a Expr, &'a Expr, &'a Expr, &'a Expr)> {
        let [first, last] = &body.instructions[..] else {
            return None;
        };
        let (binding, start) = binding(first)?;
        let send = evaluate(last)?;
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
        let ExprKind::Call { args, .. } = &start.kind else {
            return None;
        };
        if binding != self.binding
            || name != "Send"
            || !matches!(&operand.kind,ExprKind::Ident(n) if n==binding)
            || (send.id, receiver.id, start.id, operand.id)
                != (
                    self.send(),
                    self.receiver(),
                    self.child_start(),
                    self.operand(),
                )
            || !args
                .iter()
                .map(|a| a.id)
                .eq(self.start.args.iter().copied())
        {
            return None;
        }
        Some((send, receiver, start, operand))
    }

    pub(super) fn prove(p: &CheckedProject, worker: &str) -> Option<Self> {
        let main = p.functions.get(&p.main_key()?)?;
        let (entry, mut trace) = checked_body_where(
            p,
            main,
            false,
            &[],
            |block| {
                let mut names = BTreeSet::new();
                block.stmts.iter().all(|s| match s {
                    Stmt::Let {
                        name,
                        mutable: false,
                        ..
                    } => names.insert(name.as_str()),
                    Stmt::While { body, .. } => matches!(&body.stmts[..], [Stmt::Expr(_)]),
                    Stmt::Expr(_) => true,
                    _ => false,
                })
            },
            |ops| Some((Entry::decode(p, ops)?, Trace::read(ops)?)),
        )?;
        let parent = p.functions.get(&entry.parent)?;
        let signature = [I32, owner(), signal_type(), transport()];
        let (start, sent, operand, binding, callback_trace) = checked_body_where(
            p,
            parent,
            false,
            &signature,
            |body| {
                matches!(
                    &body.stmts[..],
                    [
                        Stmt::Let {
                            mutable: false,
                            ty: None,
                            ..
                        },
                        Stmt::Expr(_)
                    ]
                )
            },
            |ops| {
                let [first, second] = ops else {
                    return None;
                };
                let (name, expr) = binding(first)?;
                if parent.params.iter().any(|(param, _)| param == name) {
                    return None;
                }
                let start = Start::prove(p, expr, &parent.params[..3])?;
                let (sent, operand) = send_task(p, second, &parent.params[3].0)?;
                if start.key != worker || local_name(p, operand, &Type::Task)? != name {
                    return None;
                }
                Some((start, sent, operand.id, name.to_owned(), Trace::read(ops)?))
            },
        )?;
        // Each body has already been compared with freshly lowered source.
        // Extend the trace so cross-body duplicate IDs are rejected too.
        trace.ids.extend(callback_trace.ids);
        trace.names.extend(callback_trace.names);
        let proof = Self {
            entry,
            start,
            sent,
            operand,
            binding,
            trace,
        };
        proof.handoff(executable_body(p, parent).ok()??)?;
        Some(proof)
    }
}

fn cancelled(p: &CheckedProject, stmt: &Instruction, handle: &str) -> Option<()> {
    let test = assertion(p, stmt, "Assert")?;
    let (joined, failed) = pair(p, test, BinOp::And)?;
    let (join, cancelled) = pair(p, joined, BinOp::And)?;
    check_task(p, join, handle, "Join", false)?;
    check_task(p, cancelled, handle, "IsCancelled", true)?;
    check_task(p, failed, handle, "IsFailed", false)?;
    Some(())
}

impl Entry {
    fn decode(p: &CheckedProject, ops: &[Instruction]) -> Option<Self> {
        let [retain, baseline, out, transport_create, ms, service_start, probe, before, gate, rest @ ..] =
            ops
        else {
            return None;
        };
        let [submit, receive, waiting, parked, cancel_gate, cancel, join_child, join_owner, empty, restored, stop, end] =
            rest
        else {
            return None;
        };
        let (arc, new) = binding(retain)?;
        let [payload] = builtin(p, new, "Arc.New")? else {
            return None;
        };
        let (count, initial) = binding(baseline)?;
        strong_count(p, initial, arc)?;
        let (delay, value) = binding(ms)?;
        if !integer(p, payload, 233)
            || p.types.get(new.id as usize) != Some(&owner())
            || !integer(p, value, 60000)
            || p.types.get(value.id as usize) != Some(&I32)
        {
            return None;
        }
        let (sink, effects) = create_channel(p, out, &signal_type(), 1)?;
        let (pipe, report) = create_channel(p, transport_create, &transport(), 1)?;
        let (service, timer) = binding(service_start)?;
        let [arg] = builtin(p, timer, "Task.AfterMs")? else {
            return None;
        };
        if local_name(p, arg, &I32)? != delay
            || p.types.get(timer.id as usize) != Some(&Type::Task)
            || !literal_print(p, before)
            || !literal_print(p, parked)
            || !literal_print(p, end)
            || release_barrier(p, gate)? == release_barrier(p, cancel_gate)?
        {
            return None;
        }
        check_task(p, assertion(p, probe, "Assert")?, service, "IsDone", false)?;

        let (scope, launch) = binding(submit)?;
        let [reference, duration, held, output, observer] =
            builtin(p, launch, "Task.LaunchScoped")?
        else {
            return None;
        };
        if local_name(p, duration, &I32)? != delay
            || local_name(p, held, &owner())? != arc
            || local_name(p, output, &signal_type())? != sink
            || local_name(p, observer, &transport())? != pipe
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let parent = callback(p, reference)?;
        let (child, received) = receive_task(p, receive, pipe)?;
        let (a, b) = pair(p, assertion(p, waiting, "Assert")?, BinOp::And)?;
        check_task(p, a, child, "IsDone", false)?;
        check_task(p, b, scope, "IsDone", false)?;
        check_task(p, assertion(p, cancel, "Assert")?, scope, "Cancel", true)?;
        cancelled(p, join_child, child)?;
        cancelled(p, join_owner, scope)?;

        let (len, zero) = equal(p, empty)?;
        let (queue, []) = method(p, len, "Len")? else {
            return None;
        };
        let (current, saved) = equal(p, restored)?;
        if local_name(p, queue, &signal_type())? != sink
            || !integer(p, zero, 0)
            || p.types.get(len.id as usize) != Some(&I32)
            || local_name(p, saved, &I64)? != count
        {
            return None;
        }
        strong_count(p, current, arc)?;
        // The service is never an argument of the parent's launch. Its own
        // Cancel must run successfully before its final negative Join.
        let (release, join) = pair(p, assertion(p, stop, "Assert")?, BinOp::And)?;
        check_task(p, release, service, "Cancel", true)?;
        check_task(p, join, service, "Join", false)?;
        Some(Self {
            parent: parent.key.clone(),
            launch: launch.id,
            reference: reference.id,
            service: timer.id,
            effects,
            report,
            received,
        })
    }
}
