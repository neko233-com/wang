//! A scoped callback receives *its own* Task. That value is a synchronous
//! Join operand, never a second subscription or a synthetic TaskOutcome.
use super::*;
use crate::builtins::{self, handle_id, scope_handoff_available, ResumeJoin, TaskOutcome};
use crate::ir::{AsyncAncestor, RESUME_SLOTS};
use std::sync::OnceLock;

struct Flight {
    project: std::sync::Weak<CheckedProject>,
    launch: ExprId,
    scope: i64,
    // Only this invocation may read or release these three private channels.
    handles: [i64; 4],
    observer: OnceLock<i64>,
}

impl Flight {
    fn matches(&self, p: &CheckedProject, a: &AsyncAncestor) -> bool {
        self.launch == a.launch() && std::ptr::eq(self.project.as_ptr(), p)
    }

    fn captures(&self, slots: &[Option<SendValue>; RESUME_SLOTS]) -> bool {
        matches!(slots, [
            Some(SendValue::Handle {name:a, id:first}),
            Some(SendValue::Handle {name:b, id:parent}),
            Some(SendValue::Handle {name:c, id:answer}), None
        ] if a=="Task" && b=="Task" && c=="Channel" && *first==self.handles[0]
            && *parent==self.scope && *answer==self.handles[3])
    }
}

fn captures(args: &[Value]) -> Option<[i64; 4]> {
    let [stable, selves, children, answer] = args else {
        return None;
    };
    Some([
        handle_id(stable, "Task")?,
        handle_id(selves, "Channel")?,
        handle_id(children, "Channel")?,
        handle_id(answer, "Channel")?,
    ])
}

pub(super) struct Driver {
    flight: Arc<Flight>,
    self_sent: bool,
    received: bool,
}

impl Drop for Driver {
    fn drop(&mut self) {
        if !self.self_sent {
            builtins::close_drain_input(self.flight.handles[1]);
        }
    }
}

#[derive(PartialEq, Eq)]
enum Phase {
    Queued,
    Entered,
    Received,
    Starting,
    Admitted,
    Published,
}

pub(crate) struct Parent {
    flight: Arc<Flight>,
    phase: Phase,
}

impl Drop for Parent {
    fn drop(&mut self) {
        if self.phase != Phase::Published {
            let f = &self.flight;
            builtins::abort_scope_handoff(f.scope, f.handles[2], f.observer.get().copied());
        }
    }
}

pub(crate) struct Child {
    flight: Arc<Flight>,
    task: Option<i64>,
    ready: bool,
}

impl Child {
    pub(super) fn bind_frame(&mut self, id: i64) {
        self.task = Some(id);
    }

    pub(super) fn accept(
        &mut self,
        p: &CheckedProject,
        a: &AsyncAncestor,
        task: Option<i64>,
        flag: Option<&Arc<TaskCancellation>>,
        slots: &[Option<SendValue>; RESUME_SLOTS],
        result: ResumeJoin,
    ) -> bool {
        let Some(id) = task else { return false };
        if self.ready
            || !self.flight.matches(p, a)
            || self.task != task
            || !self.flight.captures(slots)
            || result != ResumeJoin::Terminal(TaskOutcome::Completed)
            || !builtins::has_active_parent(id, self.flight.scope, flag)
        {
            return false;
        }
        self.ready = true;
        true
    }
}

impl<H: Host> Vm<H> {
    pub(super) fn enter_ancestor_job(
        &mut self,
        p: &CheckedProject,
        key: &str,
        args: &[Value],
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let proof = p.async_ancestor_for(key);
        if proof.is_none() && self.ancestor_parent.is_none() {
            return Ok(());
        }
        let invalid = || RuntimeError::new(module, span, "missing checked ancestor callback");
        let (grant, a) = self
            .ancestor_parent
            .as_mut()
            .zip(proof)
            .ok_or_else(invalid)?;
        if !self.in_worker
            || self.call_depth != 0
            || grant.phase != Phase::Queued
            || self.current_task != Some(grant.flight.scope)
            || key != a.scope_key()
            || !grant.flight.matches(p, a)
            || captures(args) != Some(grant.flight.handles)
        {
            return Err(invalid());
        }
        grant.phase = Phase::Entered;
        Ok(())
    }

    pub(super) fn ancestor_frame_entry(
        &mut self,
        a: &AsyncAncestor,
        key: &str,
        direct: Option<ExprId>,
        slots: &[Option<SendValue>; RESUME_SLOTS],
        module: usize,
        span: Span,
    ) -> Result<Child, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid checked ancestor start");
        let grant = self.ancestor_parent.as_mut().ok_or_else(invalid)?;
        if !self.in_worker
            || grant.phase != Phase::Starting
            || self.current_task != Some(grant.flight.scope)
            || key != a.child_key()
            || direct != Some(a.start())
            || !grant.flight.captures(slots)
            || !grant
                .flight
                .matches(self.project.as_deref().ok_or_else(invalid)?, a)
        {
            return Err(invalid());
        }
        grant.phase = Phase::Admitted;
        Ok(Child {
            flight: grant.flight.clone(),
            task: None,
            ready: false,
        })
    }

    pub(super) fn eval_ancestor_call(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let span = expr.span;
        let invalid = || RuntimeError::new(module, span, "invalid checked ancestor handoff");
        let p = self.project.clone().ok_or_else(invalid)?;
        let a = p.async_ancestor_site(expr.id).ok_or_else(invalid)?;
        if expr.id == a.launch() {
            self.require_committed_effect(PublicationEffect::Worker, module, span)?;
            let (CallTarget::Builtin("Task.LaunchScoped"), [worker, args @ ..]) =
                (call.target, call.arguments())
            else {
                return Err(invalid());
            };
            if self.in_worker
                || self.current_task.is_some()
                || self.call_depth != 2
                || self.ancestor_driver.is_some()
                || worker.id != a.worker_ref()
                || !a.matches(&p)
            {
                return Err(invalid());
            }
            let Value::Fn(function) = self.eval(module, scopes, worker)? else {
                return Err(invalid());
            };
            if format!("m{}::{}", function.module, function.name) != a.scope_key() {
                return Err(invalid());
            }
            let values = self.eval_args(module, scopes, args)?;
            let handles = captures(&values).ok_or_else(invalid)?;
            for i in 1..4 {
                if !scope_handoff_available(handles[i]) || handles[1..i].contains(&handles[i]) {
                    return Err(invalid());
                }
            }
            let pool = self.ensure_scheduler();
            builtins::resume_target(&values[0], pool.identity(), module, span)?;
            let args = values
                .iter()
                .map(SendValue::from_value)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|why| RuntimeError::new(module, span, why))?;
            self.require_unowned_typed_site(module, span)?;
            let (scope, flag) = builtins::create_task_state(None, None, pool.identity());
            let flight = Arc::new(Flight {
                project: Arc::downgrade(&p),
                launch: a.launch(),
                scope,
                handles,
                observer: OnceLock::new(),
            });
            self.ancestor_driver = Some(Driver {
                flight: flight.clone(),
                self_sent: false,
                received: false,
            });
            let job = JobPermit::Ancestor(Parent {
                flight,
                phase: Phase::Queued,
            });
            if !pool.submit_task(
                p,
                function.module,
                function.name.clone(),
                args,
                scope,
                flag,
                false,
                Some(job),
                None,
            ) {
                return Err(RuntimeError::new(
                    module,
                    span,
                    "could not dispatch ancestor callback",
                ));
            }
            return Ok(builtins::task_object(scope));
        }
        let CallTarget::BuiltinMethod { name, receiver } = call.target else {
            return Err(invalid());
        };
        if expr.id == a.join() {
            let grant = self.ancestor_child.take().ok_or_else(invalid)?;
            let task = self.current_task.ok_or_else(invalid)?;
            if !grant.ready
                || grant.task != Some(task)
                || !grant.flight.matches(&p, a)
                || name != "Join"
                || receiver.id != a.join_receiver()
                || !call.arguments().is_empty()
            {
                return Err(invalid());
            }
            let observed = self.eval(module, scopes, receiver)?;
            if handle_id(&observed, "Task") != Some(grant.flight.scope)
                || !builtins::has_active_parent(task, grant.flight.scope, self.cancel_flag.as_ref())
            {
                return Err(invalid());
            }
            // Use the regular cancellation-first synchronous cycle check.
            // Never subscribe, park, or synthesize a terminal result.
            return builtins::call_task_method(self, "Join", &observed, module, span);
        }
        let channel = self.eval(module, scopes, receiver)?;
        let id = handle_id(&channel, "Channel").ok_or_else(invalid)?;
        if expr.id == a.self_receive() || expr.id == a.send() {
            let grant = self.ancestor_parent.as_mut().ok_or_else(invalid)?;
            let f = grant.flight.clone();
            if !self.in_worker || !f.matches(&p, a) || self.current_task != Some(f.scope) {
                return Err(invalid());
            }
            if expr.id == a.self_receive() {
                if grant.phase != Phase::Entered
                    || name != "Receive"
                    || !call.arguments().is_empty()
                    || id != f.handles[1]
                {
                    return Err(invalid());
                }
                let own = builtins::call_method(self, "Receive", channel, vec![], module, span)?;
                if handle_id(&own, "Task") != Some(f.scope) {
                    return Err(invalid());
                }
                self.ancestor_parent.as_mut().ok_or_else(invalid)?.phase = Phase::Received;
                return Ok(own);
            }
            let [start] = call.arguments() else {
                return Err(invalid());
            };
            if grant.phase != Phase::Received
                || name != "Send"
                || id != f.handles[2]
                || !a.matches_delivery(expr.id, receiver.id, start.id)
                || !scope_handoff_available(id)
            {
                return Err(invalid());
            }
            grant.phase = Phase::Starting;
            let observer = self.eval(module, scopes, start)?;
            let mut grant = self.ancestor_parent.take().ok_or_else(invalid)?;
            if grant.phase != Phase::Admitted {
                return Err(invalid());
            }
            let child = handle_id(&observer, "Task").ok_or_else(invalid)?;
            f.observer.set(child).map_err(|_| invalid())?;
            let sent = builtins::call_method(self, "Send", channel, vec![observer], module, span)?;
            grant.phase = Phase::Published;
            return Ok(sent);
        }

        let driver = self.ancestor_driver.as_ref().ok_or_else(invalid)?;
        let f = driver.flight.clone();
        if !f.matches(&p, a)
            || self.in_worker
            || self.current_task.is_some()
            || self.call_depth != 2
        {
            return Err(invalid());
        }
        if expr.id == a.self_send() {
            let [scope] = call.arguments() else {
                return Err(invalid());
            };
            if driver.self_sent || name != "Send" || id != f.handles[1] {
                return Err(invalid());
            }
            let own = self.eval(module, scopes, scope)?;
            if handle_id(&own, "Task") != Some(f.scope) {
                return Err(invalid());
            }
            let sent = builtins::call_method(self, "Send", channel, vec![own], module, span)?;
            self.ancestor_driver.as_mut().ok_or_else(invalid)?.self_sent = true;
            return Ok(sent);
        }
        if !driver.self_sent || name != "Receive" || !call.arguments().is_empty() {
            return Err(invalid());
        }
        if expr.id == a.receive() && !driver.received && id == f.handles[2] {
            let child = builtins::call_method(self, "Receive", channel, vec![], module, span)?;
            if handle_id(&child, "Task") != Some(*f.observer.get().ok_or_else(invalid)?) {
                return Err(invalid());
            }
            self.ancestor_driver.as_mut().ok_or_else(invalid)?.received = true;
            return Ok(child);
        }
        if expr.id == a.answer_receive() && driver.received && id == f.handles[3] {
            drop(self.ancestor_driver.take());
            return builtins::call_method(self, "Receive", channel, vec![], module, span);
        }
        Err(invalid())
    }
}
