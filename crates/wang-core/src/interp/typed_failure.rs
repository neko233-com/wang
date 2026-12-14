//! One checked worker publishes two *different* linked children in order.
//! The first is a typed branch, the second an ordinary scoped sibling.
//! The branch grant and the two-observer publication guard never share
//! responsibility for closing a channel or cancelling an uncommitted child.
use super::*;
use crate::builtins::{self, failure_handoff_available, handle_id, scope_handoff_available};
use crate::ir::AsyncFailure;
use std::sync::OnceLock;

struct Observers {
    // [stable, gated target, sibling gate, observer channel]
    handles: [i64; 4],
    tasks: [OnceLock<i64>; 2],
}

fn handles(args: &[Value]) -> Option<[i64; 4]> {
    let [first, target, siblings, children] = args else {
        return None;
    };
    Some([
        handle_id(first, "Task")?,
        handle_id(target, "Task")?,
        handle_id(siblings, "Channel")?,
        handle_id(children, "Channel")?,
    ])
}

pub(super) struct FailureRoot {
    launch: ExprId,
    target: i64,
    ready: i64,
    ready_seen: bool,
    observers: Option<Arc<Observers>>,
    received: usize,
    // Remove a gate only after its real Send returned successfully.
    gates: [Option<i64>; 2],
}

impl Drop for FailureRoot {
    fn drop(&mut self) {
        for id in self.gates.into_iter().flatten() {
            builtins::close_drain_input(id);
        }
    }
}

struct Sender {
    scope: i64,
    observers: Arc<Observers>,
    entered: bool,
    committed: usize,
    unpublished: Option<i64>,
    #[cfg(test)]
    before_second: Option<Box<dyn FnOnce(i64, i64) + Send>>,
}

impl Drop for Sender {
    fn drop(&mut self) {
        if self.committed < 2 {
            // Closing a channel does not drain its buffer. If the second Send
            // fails, the first observer remains valid whether read or queued.
            builtins::abort_scope_handoff(self.scope, self.observers.handles[3], self.unpublished);
        }
    }
}

impl Sender {
    fn publish<H: Host>(
        &mut self,
        vm: &mut Vm<H>,
        channel: Value,
        task: Value,
        module: usize,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid scoped observer identity");
        let id = handle_id(&task, "Task").ok_or_else(invalid)?;
        if self.observers.tasks[0].get() == Some(&id) {
            return Err(invalid());
        }
        self.unpublished = Some(id);
        // Record identity before making the handle visible. A receipt alone
        // never authorizes progress: the consumer must really Receive it.
        self.observers.tasks[self.committed]
            .set(id)
            .map_err(|_| invalid())?;
        #[cfg(test)]
        if self.committed == 1 {
            if let Some(probe) = self.before_second.take() {
                probe(*self.observers.tasks[0].get().expect("first commit"), id);
            }
        }
        let result = builtins::call_method(vm, "Send", channel, vec![task], module, span)?;
        self.unpublished = None;
        self.committed += 1;
        Ok(result)
    }
}

enum FailureJob {
    Scope(Sender),
    Sibling { gate: i64 },
}

// Authenticated on entry, including the ordinary sibling. The sibling
// job carries no authority to start a frame or publish another observer.
pub(crate) struct Entry {
    program: std::sync::Weak<CheckedProject>,
    launch: ExprId,
    task: i64,
    job: FailureJob,
}

impl Entry {
    #[cfg(all(
        test,
        target_os = "windows",
        target_arch = "x86_64",
        target_env = "msvc"
    ))]
    pub(crate) fn before_second(&mut self, probe: impl FnOnce(i64, i64) + Send + 'static) {
        let FailureJob::Scope(sender) = &mut self.job else {
            panic!("expected sender")
        };
        sender.before_second = Some(Box::new(probe));
    }

    pub(super) fn sibling_gate(&self) -> Option<i64> {
        match &self.job {
            FailureJob::Sibling { gate } => Some(*gate),
            FailureJob::Scope(_) => None,
        }
    }
}

impl<H: Host> Vm<H> {
    pub(super) fn enter_failure_job(
        &mut self,
        p: &CheckedProject,
        key: &str,
        args: &[Value],
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let proof = p.async_failure_for(key);
        if proof.is_none() && self.failure_job.is_none() {
            return Ok(());
        }
        let invalid = || RuntimeError::new(module, span, "missing checked failure tree entry");
        let (mut entry, f) = self.failure_job.take().zip(proof).ok_or_else(invalid)?;
        if !self.in_worker
            || self.call_depth != 0
            || self.current_task != Some(entry.task)
            || !std::ptr::eq(entry.program.as_ptr(), p)
            || entry.launch != f.launch()
        {
            return Err(invalid());
        }
        match &mut entry.job {
            FailureJob::Scope(sender)
                if key == f.scope_key()
                    && !sender.entered
                    && sender.scope == entry.task
                    && handles(args) == Some(sender.observers.handles) =>
            {
                sender.entered = true;
                self.failure_job = Some(entry);
            }
            FailureJob::Sibling { gate }
                if key == f.sibling_key()
                    && matches!(args, [value] if handle_id(value, "Channel") == Some(*gate)) => {}
            _ => return Err(invalid()),
        }
        Ok(())
    }

    pub(super) fn eval_failure_call(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let span = expr.span;
        let invalid = || RuntimeError::new(module, span, "invalid checked failure tree handoff");
        let p = self.project.clone().ok_or_else(invalid)?;
        let f = p.async_failure_site(expr.id).ok_or_else(invalid)?;
        if f.sends().contains(&expr.id) {
            let mut entry = self.failure_job.take().ok_or_else(invalid)?;
            let FailureJob::Scope(sender) = &mut entry.job else {
                return Err(invalid());
            };
            let (
                CallTarget::BuiltinMethod {
                    name: "Send",
                    receiver,
                },
                [operand],
            ) = (call.target, call.arguments())
            else {
                return Err(invalid());
            };
            let [first, target, _, children] = sender.observers.handles;
            if !sender.entered
                || self.current_task != Some(sender.scope)
                || !self.in_worker
                || entry.launch != f.launch()
                || !std::ptr::eq(entry.program.as_ptr(), &*p)
                || f.sends().get(sender.committed) != Some(&expr.id)
                || !f.matches_delivery(expr.id, receiver.id, operand.id)
                || !failure_handoff_available(children, sender.committed)
            {
                return Err(invalid());
            }
            let channel = self.eval(module, scopes, receiver)?;
            if handle_id(&channel, "Channel") != Some(children) {
                return Err(invalid());
            }
            let observer = if sender.committed == 0 {
                if operand.id != f.parent_start() || self.drain_permit.is_some() {
                    return Err(invalid());
                }
                self.drain_permit = Some(DrainPermit::branch(
                    &p,
                    f.launch(),
                    sender.scope,
                    [first, target],
                ));
                let started = self.eval(module, scopes, operand);
                let unused = self.drain_permit.take().is_some();
                let task = started?;
                if unused {
                    return Err(invalid());
                }
                task
            } else {
                if operand.id != f.sibling_launch() {
                    return Err(invalid());
                }
                let resolution = self.resolution(operand.id);
                let call = Call::lower(operand, &resolution).ok_or_else(invalid)?;
                self.launch_failure_job(module, scopes, operand, call, &p, f, Some(sender))?
            };
            let result = sender.publish(self, channel, observer, module, span)?;
            if sender.committed < 2 {
                self.failure_job = Some(entry);
            }
            return Ok(result);
        }
        // The main-only direct driver is entered through the existing
        // checked edge, never by a host name or a second callback.
        if self.in_worker || self.current_task.is_some() || self.call_depth != 2 {
            return Err(invalid());
        }
        if expr.id == f.target_launch() || expr.id == f.launch() {
            return self.launch_failure_job(module, scopes, expr, call, &p, f, None);
        }
        let CallTarget::BuiltinMethod { name, receiver } = call.target else {
            return Err(invalid());
        };
        let channel = self.eval(module, scopes, receiver)?;
        let root = self
            .failure_root
            .as_ref()
            .filter(|r| r.launch == f.launch())
            .ok_or_else(invalid)?;
        let id = handle_id(&channel, "Channel").ok_or_else(invalid)?;
        if name == "Receive" && call.arguments().is_empty() {
            let ready = expr.id == f.ready_receive();
            if ready {
                if root.ready_seen || root.ready != id {
                    return Err(invalid());
                }
            } else if f.receives().get(root.received) != Some(&expr.id)
                || root.observers.as_ref().map(|o| o.handles[3]) != Some(id)
            {
                return Err(invalid());
            }
            let value = builtins::call_method(self, "Receive", channel, vec![], module, span)?;
            let root = self.failure_root.as_mut().ok_or_else(invalid)?;
            if ready {
                root.ready_seen = true;
            } else {
                let observers = root.observers.as_ref().ok_or_else(invalid)?;
                let expected = *observers.tasks[root.received].get().ok_or_else(invalid)?;
                if handle_id(&value, "Task") != Some(expected) {
                    return Err(invalid());
                }
                root.received += 1;
            }
            return Ok(value);
        }
        let [one] = call.arguments() else {
            return Err(invalid());
        };
        let index = usize::from(root.gates[0].is_none());
        if name != "Send"
            || !matches!(one.kind, ExprKind::Int(1))
            || root.received != 2
            || expr.id != [f.release(), f.sibling_release()][index]
            || root.gates[index] != Some(id)
        {
            return Err(invalid());
        }
        let value = self.eval(module, scopes, one)?;
        let sent = builtins::call_method(self, "Send", channel, vec![value], module, span)?;
        self.failure_root.as_mut().ok_or_else(invalid)?.gates[index] = None;
        Ok(sent)
    }

    fn launch_failure_job(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
        p: &Arc<CheckedProject>,
        f: &AsyncFailure,
        sender: Option<&Sender>,
    ) -> Result<Value, RuntimeError> {
        let span = expr.span;
        let invalid = || RuntimeError::new(module, span, "invalid failure tree admission");
        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        let [worker, args @ ..] = call.arguments() else {
            return Err(invalid());
        };
        let target = expr.id == f.target_launch();
        if !f.matches(p)
            || !(if target {
                matches!(call.target, CallTarget::Builtin("Task.Launch"))
                    && matches!(args,[_,gate] if gate.id == f.target_gate())
                    && self.failure_root.is_none()
                    && sender.is_none()
            } else {
                matches!(call.target, CallTarget::Builtin("Task.LaunchScoped"))
                    && if sender.is_some() {
                        expr.id == f.sibling_launch() && worker.id == f.sibling_ref()
                    } else {
                        expr.id == f.launch() && worker.id == f.worker_ref()
                    }
            })
        {
            return Err(invalid());
        }
        let Value::Fn(function) = self.eval(module, scopes, worker)? else {
            return Err(invalid());
        };
        let values = self.eval_args(module, scopes, args)?;
        let captures = values
            .iter()
            .map(SendValue::from_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|message| RuntimeError::new(module, span, message))?;
        let pool = self.ensure_scheduler();
        let key = format!("m{}::{}", function.module, function.name);
        self.require_unowned_typed_site(module, span)?;
        let (id, flag, permit) = if let Some(sender) = sender {
            let gate = sender.observers.handles[2];
            if key != f.sibling_key()
                || !matches!(values.as_slice(),[arg] if handle_id(arg,"Channel")==Some(gate))
                || self.current_task != Some(sender.scope)
                || sender.committed != 1
            {
                return Err(invalid());
            }
            let (id, flag) = builtins::create_task_state(None, self.current_task, pool.identity());
            (
                id,
                flag,
                JobPermit::Failure(Entry {
                    program: Arc::downgrade(p),
                    launch: f.launch(),
                    task: id,
                    job: FailureJob::Sibling { gate },
                }),
            )
        } else if target {
            let [ready, gate] = values.as_slice() else {
                return Err(invalid());
            };
            let ready = handle_id(ready, "Channel").ok_or_else(invalid)?;
            let gate = handle_id(gate, "Channel").ok_or_else(invalid)?;
            if ready == gate
                || !scope_handoff_available(ready)
                || !scope_handoff_available(gate)
                || !pool.can_dispatch_drain()
            {
                return Err(invalid());
            }
            let (id, flag) = builtins::create_task_state(None, None, pool.identity());
            self.failure_root = Some(FailureRoot {
                launch: f.launch(),
                target: id,
                ready,
                ready_seen: false,
                observers: None,
                received: 0,
                gates: [Some(gate), None],
            });
            (
                id,
                flag,
                JobPermit::FailureGate(typed_drain::ReadyGuard::new(
                    ready,
                    gate,
                    id,
                    (function.module, function.name.clone()),
                )),
            )
        } else {
            let root = self.failure_root.as_mut().ok_or_else(invalid)?;
            let handles = handles(&values).ok_or_else(invalid)?;
            let [first, target, siblings, children] = handles;
            if key != f.scope_key()
                || root.launch != f.launch()
                || !root.ready_seen
                || root.observers.is_some()
                || target != root.target
                || first == target
                || siblings == children
                || [siblings, children]
                    .iter()
                    .any(|id| *id == root.ready || Some(*id) == root.gates[0])
                || !scope_handoff_available(siblings)
                || !failure_handoff_available(children, 0)
            {
                return Err(invalid());
            }
            for task in &values[..2] {
                builtins::resume_target(task, pool.identity(), module, span)?;
            }
            let observers = Arc::new(Observers {
                handles,
                tasks: Default::default(),
            });
            root.observers = Some(observers.clone());
            root.gates[1] = Some(siblings);
            let (id, flag) = builtins::create_task_state(None, None, pool.identity());
            let job = FailureJob::Scope(Sender {
                scope: id,
                observers,
                entered: false,
                committed: 0,
                unpublished: None,
                #[cfg(test)]
                before_second: None,
            });
            (
                id,
                flag,
                JobPermit::Failure(Entry {
                    program: Arc::downgrade(p),
                    launch: f.launch(),
                    task: id,
                    job,
                }),
            )
        };
        if !pool.submit_task(
            p.clone(),
            function.module,
            function.name.clone(),
            captures,
            id,
            flag,
            false,
            Some(permit),
            None,
        ) {
            return Err(RuntimeError::new(
                module,
                span,
                "could not dispatch checked failure tree",
            ));
        }
        Ok(builtins::task_object(id))
    }
}
