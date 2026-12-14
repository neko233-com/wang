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
    releases_gate: bool,
}

impl ReadyGuard {
    pub(super) fn new(ready: i64, gate: i64, target: i64, worker: (usize, String)) -> Self {
        Self {
            ready,
            gate,
            target,
            worker,
            complete: false,
            releases_gate: false,
        }
    }
    pub(super) fn release(input: i64, gate: i64, task: i64, worker: (usize, String)) -> Self {
        let mut grant = Self::new(input, gate, task, worker);
        grant.releases_gate = true;
        grant
    }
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
            if self.releases_gate {
                builtins::close_drain_input(self.gate);
            }
        }
    }
}

pub(crate) enum JobPermit {
    Observer(ScopePermit),
    Deadline(typed_deadline_scope::Parent),
    Ancestor(typed_ancestor::Parent),
    Select(typed_select::Parent),
    Scheduled(Box<typed_scheduled::Parent>),
    Gated(ReadyGuard),
    Drain(DrainPermit),
    Failure(typed_failure::Entry),
    FailureGate(ReadyGuard),
}

impl JobPermit {
    pub(crate) fn private_failure_gate(&self) -> Option<i64> {
        match self {
            Self::FailureGate(guard) => Some(guard.gate),
            Self::Failure(entry) => entry.sibling_gate(),
            _ => None,
        }
    }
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
    tasks: [i64; 2],
    announcement: Option<i64>,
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

// Both shapes have one PC1 delivery from slot 0 and may forward only
// slot 1. Only the drain shape also carries an announcement channel.
#[derive(Clone, Copy)]
pub(super) struct NestedEdge<'a> {
    launch: ExprId,
    pub(super) parent: &'a str,
    parent_start: ExprId,
    leaf: &'a str,
    leaf_start: ExprId,
    pub(super) await_id: ExprId,
    pub(super) operand: ExprId,
    announces: bool,
}

impl<'a> NestedEdge<'a> {
    pub(super) fn lookup(p: &'a CheckedProject, key: &str) -> Option<Self> {
        if let Some(d) = p.async_drain_for(key) {
            return Some(Self {
                launch: d.launch(),
                parent: d.parent_key(),
                parent_start: d.parent_start(),
                leaf: d.leaf_key(),
                leaf_start: d.leaf_start(),
                await_id: d.await_id(),
                operand: d.operand(),
                announces: true,
            });
        }
        let f = p.async_failure_for(key)?;
        Some(Self {
            launch: f.launch(),
            parent: f.parent_key(),
            parent_start: f.parent_start(),
            leaf: f.leaf_key(),
            leaf_start: f.leaf_start(),
            await_id: f.await_id(),
            operand: f.operand(),
            announces: false,
        })
    }
}

impl DrainPermit {
    pub(super) fn branch(
        p: &Arc<CheckedProject>,
        launch: ExprId,
        task: i64,
        tasks: [i64; 2],
    ) -> Self {
        Self {
            program: Arc::downgrade(p),
            launch,
            task,
            tasks,
            announcement: None,
            phase: Phase::Entered,
        }
    }

    pub(super) fn matches_edge(&self, edge: NestedEdge<'_>) -> bool {
        self.launch == edge.launch && self.announcement.is_some() == edge.announces
    }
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
            || self.announcement.is_none()
            || roles(args)
                != self
                    .announcement
                    .map(|id| [self.tasks[0], self.tasks[1], id])
        {
            return false;
        }
        self.phase = Phase::Entered;
        true
    }

    fn captures_match(&self, captures: &[Option<SendValue>; RESUME_SLOTS]) -> bool {
        slot(&captures[0], "Task") == Some(self.tasks[0])
            && slot(&captures[1], "Task") == Some(self.tasks[1])
            && match self.announcement {
                Some(id) => slot(&captures[2], "Channel") == Some(id),
                None => captures[2].is_none(),
            }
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
        self.phase = if self.announcement.is_some() {
            Phase::Registered(child)
        } else {
            // The branch owns this leaf through its ordinary drain link.
            Phase::Published
        };
    }
}

impl Drop for DrainPermit {
    fn drop(&mut self) {
        // A branch grant never owns the two-observer channel. In particular
        // a capacity-failed branch still has a publishable Failed observer.
        let Some(announcement) = self.announcement else {
            return;
        };
        if self.phase != Phase::Published {
            let leaf = match self.phase {
                Phase::Registered(id) => Some(id),
                _ => None,
            };
            // This private sender is gone. No cancellation of the unrelated
            // target: closing the announcement lets the root release its gate.
            builtins::abort_scope_handoff(self.task, announcement, leaf);
        }
    }
}

impl<H: Host> Vm<H> {
    pub(crate) fn install_job_permit(&mut self, permit: Option<JobPermit>) -> Option<ReadyGuard> {
        match permit {
            Some(JobPermit::Observer(permit)) => self.scope_permit = Some(permit),
            Some(JobPermit::Deadline(permit)) => self.deadline_parent = Some(permit),
            Some(JobPermit::Ancestor(permit)) => self.ancestor_parent = Some(permit),
            Some(JobPermit::Select(permit)) => self.select_parent = Some(permit),
            Some(JobPermit::Scheduled(permit)) => self.scheduled_parent = Some(permit),
            Some(JobPermit::Drain(permit)) => self.drain_permit = Some(permit),
            Some(JobPermit::Failure(job)) => self.failure_job = Some(job),
            Some(JobPermit::Gated(guard) | JobPermit::FailureGate(guard)) => return Some(guard),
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
            if permit.announcement.is_none()
                || handle_id(&channel, "Channel") != permit.announcement
            {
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
        self.require_unowned_typed_site(module, span)?;
        let (id, cancel) = builtins::create_task_state(None, None, pool.identity());
        let (ready, gate, child) = prepare;
        let permit = if let Some(slots) = child {
            self.drain_root.as_mut().expect("checked root").announced = Some(slots[2]);
            JobPermit::Drain(DrainPermit {
                program: Arc::downgrade(&p),
                launch: d.launch(),
                task: id,
                tasks: [slots[0], slots[1]],
                announcement: Some(slots[2]),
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
            JobPermit::Gated(ReadyGuard::new(
                ready,
                gate,
                id,
                (function.module, function.name.clone()),
            ))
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
            None,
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
        d: NestedEdge<'_>,
        key: &str,
        site: Option<ExprId>,
        slots: &[Option<SendValue>; RESUME_SLOTS],
        module: usize,
        span: Span,
    ) -> Result<Option<DrainPermit>, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid nested drain child admission");
        let permit = self.drain_permit.as_ref().ok_or_else(invalid)?;
        if self.current_task != Some(permit.task) || !self.in_worker || !permit.matches_edge(d) {
            return Err(invalid());
        }
        if key == d.parent
            && site == Some(d.parent_start)
            && permit.phase == Phase::Entered
            && permit.captures_match(slots)
        {
            return Ok(self.drain_permit.take());
        }
        if key == d.leaf
            && site == Some(d.leaf_start)
            && permit.phase == Phase::Ready
            && slot(&slots[0], "Task") == Some(permit.tasks[1])
            && slots[1..].iter().all(Option::is_none)
        {
            return Ok(None);
        }
        Err(invalid())
    }
}
