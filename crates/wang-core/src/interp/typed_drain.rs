//! Private root-to-frame handoff for a checked nested Unit drain.
//! Only the ordinary callback and its one resumed parent can own the grant.
//! The leaf uses the existing linked admission and terminal publication path.
use super::*;
use crate::builtins::{self, handle_id, scope_handoff_available, ResumeJoin, TaskOutcome};
use crate::ir::{AsyncDrain, RESUME_SLOTS};

// All three channels are fresh, exclusive, and certified by AsyncDrain.
// On success the source performs its ordinary gate.Send. On error release
// the target before the root VM waits for worker drain.
pub(super) struct DrainRoot {
    launch: ExprId,
    target: i64,
    ready: i64,
    gate: i64,
    announced: Option<i64>,
    observed_ready: bool,
    observed_announcement: bool,
}

impl DrainRoot {
    pub(super) fn finish(self, success: bool) {
        if !success || !self.observed_announcement {
            builtins::close_drain_input(self.gate);
        }
    }
}

// A rejected or unwound gated worker must not strand the *first* receive.
pub(crate) struct ReadyGuard {
    ready: i64,
    gate: i64,
    target: i64,
    worker: (usize, String),
    complete: bool,
}

impl ReadyGuard {
    pub(crate) fn matches(
        &self,
        task: Option<i64>,
        module: usize,
        name: &str,
        args: &[SendValue],
    ) -> bool {
        task == Some(self.target)
            && module == self.worker.0
            && name == self.worker.1
            && matches!(args,
                [SendValue::Handle { name: a, id: ready }, SendValue::Handle { name: b, id: gate }]
                if a == "Channel" && b == "Channel" && *ready == self.ready && *gate == self.gate)
    }

    pub(crate) fn complete(&mut self) {
        self.complete = true;
    }
}

impl Drop for ReadyGuard {
    fn drop(&mut self) {
        if !self.complete {
            builtins::close_drain_input(self.ready);
        }
    }
}

pub(crate) enum JobPermit {
    Observer(ScopePermit),
    Gated(ReadyGuard),
    Drain(DrainPermit),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Queued,
    Entered,
    Awaiting,
    Ready,
    Registered(i64),
    Published,
}

pub(crate) struct DrainPermit {
    program: std::sync::Weak<CheckedProject>,
    launch: ExprId,
    task: i64,
    slots: [i64; 3],
    phase: Phase,
}

fn roles(args: &[Value]) -> Option<[i64; 3]> {
    let [started, target, announced] = args else {
        return None;
    };
    Some([
        handle_id(started, "Task")?,
        handle_id(target, "Task")?,
        handle_id(announced, "Channel")?,
    ])
}

fn slot(value: &Option<SendValue>, kind: &str) -> Option<i64> {
    match value {
        Some(SendValue::Handle { name, id }) if name == kind => Some(*id),
        _ => None,
    }
}

impl DrainPermit {
    pub(super) fn belongs_to(&self, program: &CheckedProject) -> bool {
        std::ptr::eq(self.program.as_ptr(), program)
    }

    pub(super) fn enter(
        &mut self,
        proof: &AsyncDrain,
        key: &str,
        task: Option<i64>,
        args: &[Value],
    ) -> bool {
        if self.phase != Phase::Queued
            || task != Some(self.task)
            || self.launch != proof.launch()
            || key != proof.scope_key()
            || roles(args) != Some(self.slots)
        {
            return false;
        }
        self.phase = Phase::Entered;
        true
    }

    fn captures_match(&self, captures: &[Option<SendValue>; RESUME_SLOTS]) -> bool {
        slot(&captures[0], "Task") == Some(self.slots[0])
            && slot(&captures[1], "Task") == Some(self.slots[1])
            && slot(&captures[2], "Channel") == Some(self.slots[2])
            && captures[3..].iter().all(Option::is_none)
    }

    // The scheduler has created a real linked child. Transfer the capability
    // before registration, which can requeue an already-ready target now.
    pub(crate) fn bind_frame(&mut self, id: i64) {
        self.task = id;
        self.phase = Phase::Awaiting;
    }

    pub(super) fn accept_delivery(
        &mut self,
        task: Option<i64>,
        captures: &[Option<SendValue>; RESUME_SLOTS],
        delivery: ResumeJoin,
    ) -> bool {
        if self.phase != Phase::Awaiting
            || task != Some(self.task)
            || !self.captures_match(captures)
            || delivery != ResumeJoin::Terminal(TaskOutcome::Completed)
        {
            return false;
        }
        self.phase = Phase::Ready;
        true
    }

    pub(super) fn registered(&mut self, child: i64) {
        self.phase = Phase::Registered(child);
    }
}

impl Drop for DrainPermit {
    fn drop(&mut self) {
        if self.phase != Phase::Published {
            let leaf = match self.phase {
                Phase::Registered(id) => Some(id),
                _ => None,
            };
            // This private sender is gone. No cancellation of the unrelated
            // target: closing the announcement lets the root release its gate.
            builtins::abort_scope_handoff(self.task, self.slots[2], leaf);
        }
    }
}

impl<H: Host> Vm<H> {
    pub(crate) fn install_job_permit(&mut self, permit: Option<JobPermit>) -> Option<ReadyGuard> {
        match permit {
            Some(JobPermit::Observer(permit)) => self.scope_permit = Some(permit),
            Some(JobPermit::Drain(permit)) => self.drain_permit = Some(permit),
            Some(JobPermit::Gated(guard)) => return Some(guard),
            None => {}
        }
        None
    }

    pub(super) fn eval_drain_call(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let span = expr.span;
        let invalid = || RuntimeError::new(module, span, "invalid checked nested drain handoff");
        let p = self.project.clone().ok_or_else(invalid)?;
        let d = p.async_drain_site(expr.id).ok_or_else(invalid)?;
        if expr.id == d.announce() {
            let (
                CallTarget::BuiltinMethod {
                    name: "TrySend",
                    receiver,
                },
                [one],
            ) = (call.target, call.arguments())
            else {
                return Err(invalid());
            };
            let mut permit = self.drain_permit.take().ok_or_else(invalid)?;
            if !permit.belongs_to(&p)
                || permit.launch != d.launch()
                || self.current_task != Some(permit.task)
                || !matches!(permit.phase, Phase::Registered(_))
                || !matches!(one.kind, ExprKind::Int(1))
            {
                return Err(invalid());
            }
            let channel = self.eval(module, scopes, receiver)?;
            if handle_id(&channel, "Channel") != Some(permit.slots[2]) {
                return Err(invalid());
            }
            let value = self.eval(module, scopes, one)?;
            let result =
                builtins::call_method(self, "TrySend", channel, vec![value], module, span)?;
            if !matches!(result, Value::Bool(true)) {
                return Err(invalid());
            }
            permit.phase = Phase::Published;
            return Ok(result);
        }

        if self.in_worker || self.current_task.is_some() || self.call_depth != 1 {
            return Err(invalid());
        }
        if expr.id == d.receive() || expr.id == d.ready_receive() {
            let (
                CallTarget::BuiltinMethod {
                    name: "Receive",
                    receiver,
                },
                [],
            ) = (call.target, call.arguments())
            else {
                return Err(invalid());
            };
            let channel = self.eval(module, scopes, receiver)?;
            let root = self.drain_root.as_ref().ok_or_else(invalid)?;
            let first = expr.id == d.ready_receive();
            let expected = if first && !root.observed_ready {
                root.ready
            } else if !first && root.observed_ready && !root.observed_announcement {
                root.announced.ok_or_else(invalid)?
            } else {
                return Err(invalid());
            };
            if root.launch != d.launch() || handle_id(&channel, "Channel") != Some(expected) {
                return Err(invalid());
            }
            let result = builtins::call_method(self, "Receive", channel, vec![], module, span)?;
            let root = self.drain_root.as_mut().ok_or_else(invalid)?;
            if first {
                root.observed_ready = true;
            } else {
                root.observed_announcement = true;
            }
            return Ok(result);
        }

        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        let [worker, args @ ..] = call.arguments() else {
            return Err(invalid());
        };
        let gated = expr.id == d.target_launch();
        if !d.matches(&p)
            || !(if gated {
                matches!(call.target, CallTarget::Builtin("Task.Launch"))
                    && matches!(args, [_, gate] if gate.id == d.target_gate())
                    && self.drain_root.is_none()
            } else {
                expr.id == d.launch()
                    && worker.id == d.worker_ref()
                    && matches!(call.target, CallTarget::Builtin("Task.LaunchScoped"))
            })
        {
            return Err(invalid());
        }
        let Value::Fn(function) = self.eval(module, scopes, worker)? else {
            return Err(invalid());
        };
        let args = self.eval_args(module, scopes, args)?;
        let values = args
            .iter()
            .map(SendValue::from_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| RuntimeError::new(module, span, e))?;
        let pool = self.ensure_scheduler();
        let prepare = if gated {
            let [ready, gate] = args.as_slice() else {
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
            (ready, gate, None)
        } else {
            let root = self.drain_root.as_ref().ok_or_else(invalid)?;
            let [started, target, announced] = roles(&args).ok_or_else(invalid)?;
            if format!("m{}::{}", function.module, function.name) != d.scope_key()
                || !root.observed_ready
                || root.announced.is_some()
                || root.launch != d.launch()
                || target != root.target
                || started == target
                || [root.ready, root.gate].contains(&announced)
                || !scope_handoff_available(announced)
            {
                return Err(invalid());
            }
            for task in &args[..2] {
                builtins::resume_target(task, pool.identity(), module, span)?;
            }
            (root.ready, root.gate, Some([started, target, announced]))
        };
        // Both launches are checked root calls. Only the callback's direct
        // async parent and its leaf have live task parents.
        let (id, cancel) = builtins::create_task_state(None, None, pool.identity());
        let (ready, gate, child) = prepare;
        let permit = if let Some(slots) = child {
            self.drain_root.as_mut().expect("checked root").announced = Some(slots[2]);
            JobPermit::Drain(DrainPermit {
                program: Arc::downgrade(&p),
                launch: d.launch(),
                task: id,
                slots,
                phase: Phase::Queued,
            })
        } else {
            self.drain_root = Some(DrainRoot {
                launch: d.launch(),
                target: id,
                ready,
                gate,
                announced: None,
                observed_ready: false,
                observed_announcement: false,
            });
            JobPermit::Gated(ReadyGuard {
                ready,
                gate,
                target: id,
                worker: (function.module, function.name.clone()),
                complete: false,
            })
        };
        if !pool.submit_task(
            p,
            function.module,
            function.name.clone(),
            values,
            id,
            cancel,
            false,
            Some(permit),
        ) {
            return Err(RuntimeError::new(
                module,
                span,
                "could not dispatch checked nested drain",
            ));
        }
        Ok(builtins::task_object(id))
    }

    pub(super) fn drain_frame_entry(
        &mut self,
        d: &AsyncDrain,
        key: &str,
        site: Option<ExprId>,
        slots: &[Option<SendValue>; RESUME_SLOTS],
        module: usize,
        span: Span,
    ) -> Result<Option<DrainPermit>, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid nested drain child admission");
        let permit = self.drain_permit.as_ref().ok_or_else(invalid)?;
        if self.current_task != Some(permit.task) || !self.in_worker || permit.launch != d.launch()
        {
            return Err(invalid());
        }
        if key == d.parent_key()
            && site == Some(d.parent_start())
            && permit.phase == Phase::Entered
            && permit.captures_match(slots)
        {
            return Ok(self.drain_permit.take());
        }
        if key == d.leaf_key()
            && site == Some(d.leaf_start())
            && permit.phase == Phase::Ready
            && slot(&slots[0], "Task") == Some(permit.slots[1])
            && slots[1..].iter().all(Option::is_none)
        {
            return Ok(None);
        }
        Err(invalid())
    }
}
