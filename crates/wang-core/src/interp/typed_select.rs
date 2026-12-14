//! One invocation of the certified seeded handoff. The target tasks are
//! independent. Only the published continuation is owned by the scope.
use super::*;
use crate::builtins::{self, handle_id, scope_handoff_available, ResumeJoin, TaskOutcome};
use crate::ir::{AsyncSelectScope, ResumePc, RESUME_SLOTS};
use std::sync::{
    atomic::{AtomicU8, Ordering},
    OnceLock,
};

fn parent_handles(args: &[Value]) -> Option<[i64; 4]> {
    let [first, left, pipe, out] = args else {
        return None;
    };
    Some([
        handle_id(first, "Task")?,
        handle_id(left, "Task")?,
        handle_id(pipe, "Channel")?,
        handle_id(out, "Channel")?,
    ])
}

#[derive(Default)]
pub(super) struct Root {
    ready: i64,
    targets: [i64; 3],
    gates: [Option<i64>; 3],
    received: usize,
    seed: Option<i64>,
    flight: Option<Arc<Flight>>,
    ack: bool,
    observed: bool,
    marked: bool,
    fire: Option<i64>,
    fired: bool,
}

impl Drop for Root {
    fn drop(&mut self) {
        // Only outstanding releases of this certified round. Never cancel
        // dependency Tasks, and never sweep the scheduler or channel table.
        for &id in self.gates.iter().flatten().chain(self.fire.iter()) {
            builtins::close_drain_input(id);
        }
    }
}

const ACK: u8 = 1;
const NO_MARKER: u8 = 2;

struct Flight {
    project: std::sync::Weak<CheckedProject>,
    launch: ExprId,
    scope: i64,
    targets: [i64; 3],
    pipe: i64,
    out: i64,
    observer: OnceLock<i64>,
    first: OnceLock<TaskOutcome>,
    signals: AtomicU8,
}
impl Flight {
    fn matches(&self, p: &CheckedProject, s: &AsyncSelectScope) -> bool {
        self.launch == s.launch() && std::ptr::eq(self.project.as_ptr(), p)
    }
    fn captures(&self, slots: &[Option<SendValue>; RESUME_SLOTS]) -> bool {
        slots.iter().enumerate().all(|(i, slot)| {
            let (kind, expected) = if i < 3 {
                ("Task", self.targets[i])
            } else {
                ("Channel", self.out)
            };
            matches!(slot, Some(SendValue::Handle { name, id }) if name==kind && *id==expected)
        })
    }
    fn signal(&self, bit: u8) {
        // A real Failed admission drops the frame grant before Send. Never
        // close over the pending ACK: it must remain readable ahead of EOF.
        let previous = self.signals.fetch_or(bit, Ordering::AcqRel);
        if (previous | bit) == (ACK | NO_MARKER) {
            builtins::close_drain_input(self.out);
        }
    }
    fn selected(&self) -> Option<usize> {
        Some(if *self.first.get()? == TaskOutcome::Completed {
            1
        } else {
            2
        })
    }
}

#[derive(PartialEq, Eq)]
enum Phase {
    Queued,
    Entered,
    TookSeed,
    Starting,
    Started,
    Published,
    Acked,
}

pub(crate) struct Parent {
    flight: Arc<Flight>,
    phase: Phase,
}

impl Drop for Parent {
    fn drop(&mut self) {
        if self.phase != Phase::Acked {
            let f = &self.flight;
            let unpublished = if self.phase == Phase::Published {
                None
            } else {
                f.observer.get().copied()
            };
            builtins::abort_scope_handoff(f.scope, f.pipe, unpublished);
            // A queued seed is never an observer, so the reader first waits
            // on this separate ACK, which must also wake on sender failure.
            builtins::close_drain_input(f.out);
        }
    }
}

pub(crate) struct Child {
    flight: Arc<Flight>,
    task: Option<i64>,
    pc: usize,
    marked: bool,
}

impl Drop for Child {
    fn drop(&mut self) {
        if !self.marked {
            self.flight.signal(NO_MARKER);
        }
    }
}

impl Child {
    pub(super) fn bind_frame(&mut self, id: i64) {
        self.task = Some(id);
    }

    pub(super) fn enter(
        &self,
        p: &CheckedProject,
        s: &AsyncSelectScope,
        current: Option<i64>,
        flag: Option<&Arc<TaskCancellation>>,
        captures: &[Option<SendValue>; RESUME_SLOTS],
        pc: ResumePc,
        slot: usize,
        spill: &Option<SendValue>,
        result: ResumeJoin,
    ) -> bool {
        let f = &self.flight;
        let (Some(task), ResumeJoin::Terminal(outcome)) = (current, result) else {
            return false;
        };
        if self.task != current
            || self.pc != pc.number()
            || !f.matches(p, s)
            || !f.captures(captures)
            || f.observer.get() != Some(&task)
            || !builtins::has_active_parent(task, f.scope, flag)
        {
            return false;
        }
        if self.pc == 1 {
            return slot == 0 && spill.is_none() && f.first.set(outcome).is_ok();
        }
        self.marked
            && self.valid_spill(spill)
            && match self.pc {
                2 | 3 => f.selected() == Some(slot) && slot + 1 == self.pc,
                4 => slot == 0 && f.first.get() == Some(&outcome),
                _ => false,
            }
    }

    fn valid_spill(&self, spill: &Option<SendValue>) -> bool {
        matches!(spill, Some(SendValue::Bool(left)) if self.flight.selected()==Some(if *left { 1 } else { 2 }))
    }

    pub(super) fn advance(&mut self, next: ResumePc, spill: &Option<SendValue>) -> bool {
        if !self.marked
            || !self.valid_spill(spill)
            || !match self.pc {
                1 => self.flight.selected().map(|slot| slot + 1) == Some(next.number()),
                2 | 3 => next.number() == 4,
                _ => false,
            }
        {
            return false;
        }
        self.pc = next.number();
        true
    }
}

impl<H: Host> Vm<H> {
    pub(crate) fn take_select_grant(&mut self) -> Option<ResumePermit> {
        self.select_child.take().map(ResumePermit::Select)
    }

    pub(super) fn enter_select_parent(
        &mut self,
        p: &CheckedProject,
        key: &str,
        args: &[Value],
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let proof = p.async_select_scope_for(key);
        if proof.is_none() && self.select_parent.is_none() {
            return Ok(());
        }
        let invalid = || RuntimeError::new(module, span, "missing checked select callback");
        let (grant, s) = self.select_parent.as_mut().zip(proof).ok_or_else(invalid)?;
        let f = &grant.flight;
        if !self.in_worker
            || self.call_depth != 0
            || grant.phase != Phase::Queued
            || self.current_task != Some(f.scope)
            || key != s.scope_key()
            || !f.matches(p, s)
            || parent_handles(args) != Some([f.targets[0], f.targets[1], f.pipe, f.out])
        {
            return Err(invalid());
        }
        grant.phase = Phase::Entered;
        Ok(())
    }

    pub(super) fn select_frame_entry(
        &mut self,
        s: &AsyncSelectScope,
        key: &str,
        direct: Option<ExprId>,
        slots: &[Option<SendValue>; RESUME_SLOTS],
        module: usize,
        span: Span,
    ) -> Result<Child, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid checked select start");
        let grant = self.select_parent.as_mut().ok_or_else(invalid)?;
        let f = &grant.flight;
        if !self.in_worker
            || grant.phase != Phase::Starting
            || self.current_task != Some(f.scope)
            || key != s.child_key()
            || direct != Some(s.start())
            || !f.captures(slots)
            || !f.matches(self.project.as_deref().ok_or_else(invalid)?, s)
        {
            return Err(invalid());
        }
        grant.phase = Phase::Started;
        Ok(Child {
            flight: f.clone(),
            task: None,
            pc: 1,
            marked: false,
        })
    }

    pub(super) fn eval_select_call(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let span = expr.span;
        let invalid = || RuntimeError::new(module, span, "invalid checked select handoff");
        let p = self.project.clone().ok_or_else(invalid)?;
        let s = p.async_select_scope_site(expr.id).ok_or_else(invalid)?;
        if let CallTarget::Builtin(_) = call.target {
            return self.launch_select_job(module, scopes, expr, call, &p, s);
        }
        let CallTarget::BuiltinMethod { name, receiver } = call.target else {
            return Err(invalid());
        };
        let channel = self.eval(module, scopes, receiver)?;
        let id = handle_id(&channel, "Channel").ok_or_else(invalid)?;
        let args = call.arguments();
        let recv = || name == "Receive" && args.is_empty();
        if expr.id == s.marker() {
            let grant = self.select_child.as_ref().ok_or_else(invalid)?;
            let [one] = args else { return Err(invalid()) };
            if grant.pc != 1
                || grant.marked
                || grant.flight.out != id
                || name != "TrySend"
                || !grant.flight.matches(&p, s)
                || grant.flight.first.get().is_none()
            {
                return Err(invalid());
            }
            let value = self.eval(module, scopes, one)?;
            if !matches!(value, Value::Int(1)) {
                return Err(invalid());
            }
            let sent = builtins::call_method(self, name, channel, vec![value], module, span)?;
            if !matches!(sent, Value::Bool(true)) {
                return Err(invalid());
            }
            self.select_child.as_mut().ok_or_else(invalid)?.marked = true;
            return Ok(sent);
        }
        if self.in_worker {
            let grant = self.select_parent.as_mut().ok_or_else(invalid)?;
            let f = grant.flight.clone();
            if !f.matches(&p, s) || self.current_task != Some(f.scope) {
                return Err(invalid());
            }
            if expr.id == s.take_seed() && recv() && grant.phase == Phase::Entered && id == f.pipe {
                let seed = builtins::call_method(self, name, channel, vec![], module, span)?;
                if handle_id(&seed, "Task") != Some(f.targets[2]) {
                    return Err(invalid());
                }
                self.select_parent.as_mut().ok_or_else(invalid)?.phase = Phase::TookSeed;
                return Ok(seed);
            }
            let [operand] = args else {
                return Err(invalid());
            };
            if name != "Send" {
                return Err(invalid());
            }
            if grant.phase == Phase::TookSeed
                && id == f.pipe
                && s.matches_delivery(expr.id, receiver.id, operand.id)
                && scope_handoff_available(id)
            {
                grant.phase = Phase::Starting;
                let task = self.eval(module, scopes, operand)?;
                if self.select_parent.as_ref().ok_or_else(invalid)?.phase != Phase::Started {
                    return Err(invalid());
                }
                f.observer
                    .set(handle_id(&task, "Task").ok_or_else(invalid)?)
                    .map_err(|_| invalid())?;
                let sent = builtins::call_method(self, name, channel, vec![task], module, span)?;
                self.select_parent.as_mut().ok_or_else(invalid)?.phase = Phase::Published;
                return Ok(sent);
            }
            if expr.id != s.ack() || grant.phase != Phase::Published || id != f.out {
                return Err(invalid());
            }
            let value = self.eval(module, scopes, operand)?;
            if !matches!(value, Value::Int(10)) {
                return Err(invalid());
            }
            let sent = builtins::call_method(self, name, channel, vec![value], module, span)?;
            self.select_parent.as_mut().ok_or_else(invalid)?.phase = Phase::Acked;
            f.signal(ACK);
            return Ok(sent);
        }
        if self.call_depth != 1 || self.current_task.is_some() {
            return Err(invalid());
        }
        let mut root = self.select_root.take().ok_or_else(invalid)?;
        let mut finished = false;
        let value = if recv() {
            if s.ready_receives().get(root.received) == Some(&expr.id)
                && id == root.ready
                && !root.targets.contains(&0)
            {
                root.received += 1;
            } else {
                let f = root.flight.as_ref().ok_or_else(invalid)?;
                if !f.matches(&p, s) {
                    return Err(invalid());
                }
                if expr.id == s.ack_receive() && !root.ack && id == f.out {
                    root.ack = true;
                } else if expr.id == s.receive() && root.ack && !root.observed && id == f.pipe {
                    root.observed = true;
                } else if expr.id == s.marker_receive()
                    && root.observed
                    && !root.marked
                    && id == f.out
                {
                    // The first gate has already been released or its target
                    // cancelled and joined. It is no longer a cleanup input.
                    root.gates[0] = None;
                    root.marked = true;
                } else {
                    return Err(invalid());
                }
            }
            let value = builtins::call_method(self, name, channel, vec![], module, span)?;
            if expr.id == s.receive() {
                let child = root
                    .flight
                    .as_ref()
                    .and_then(|f| f.observer.get())
                    .ok_or_else(invalid)?;
                if handle_id(&value, "Task") != Some(*child) {
                    return Err(invalid());
                }
            } else if expr.id == s.ack_receive() {
                if !matches!(value, Value::Int(10)) {
                    return Err(invalid());
                }
            } else if !matches!(value, Value::Int(1)) {
                return Err(invalid());
            }
            value
        } else {
            let [operand] = args else {
                return Err(invalid());
            };
            if name != "Send" || !scope_handoff_available(id) {
                return Err(invalid());
            }
            let value = self.eval(module, scopes, operand)?;
            if expr.id == s.seed()
                && operand.id == s.seed_operand()
                && root.received == 3
                && root.seed.is_none()
                && !root.gates.contains(&Some(id))
                && id != root.ready
                && handle_id(&value, "Task") == Some(root.targets[2])
            {
                root.seed = Some(id);
            } else if !matches!(value, Value::Int(1)) {
                return Err(invalid());
            } else if expr.id == s.fire() && root.fire == Some(id) && !root.fired {
                root.fired = true;
            } else if expr.id == s.releases()[0] && root.observed && root.gates[0] == Some(id) {
                // Real Ready path. The alternate path is the original Cancel.
            } else if let Some(i) = s.releases().iter().position(|site| *site == expr.id) {
                // Release array order is first, right, left.
                if i == 0 || !root.fired || root.gates[3 - i] != Some(id) {
                    return Err(invalid());
                }
                finished = true;
            } else {
                return Err(invalid());
            }
            let sent = builtins::call_method(self, name, channel, vec![value], module, span)?;
            if root.fire == Some(id) {
                root.fire = None;
            }
            for gate in &mut root.gates {
                if *gate == Some(id) {
                    *gate = None;
                }
            }
            sent
        };
        if !finished {
            self.select_root = Some(root);
        }
        Ok(value)
    }

    fn launch_select_job(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
        p: &Arc<CheckedProject>,
        s: &AsyncSelectScope,
    ) -> Result<Value, RuntimeError> {
        let span = expr.span;
        let invalid = || RuntimeError::new(module, span, "invalid checked select admission");
        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        let [worker, args @ ..] = call.arguments() else {
            return Err(invalid());
        };
        let parent = expr.id == s.launch();
        if self.in_worker
            || self.call_depth != 1
            || self.current_task.is_some()
            || !s.matches(p)
            || if parent {
                worker.id != s.worker_ref()
                    || !matches!(call.target, CallTarget::Builtin("Task.LaunchScoped"))
            } else {
                !matches!(call.target, CallTarget::Builtin("Task.Launch"))
            }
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
        self.require_unowned_typed_site(module, span)?;
        let new_task = || builtins::create_task_state(None, None, pool.identity());
        let (id, flag, permit) = if parent {
            let root = self.select_root.as_mut().ok_or_else(invalid)?;
            let [first, left, pipe, out] = parent_handles(&values).ok_or_else(invalid)?;
            if format!("m{}::{}", function.module, function.name) != s.scope_key()
                || root.flight.is_some()
                || root.seed != Some(pipe)
                || [first, left] != root.targets[..2]
                || !builtins::fresh_scope_channel(out, 3)
                || root.ready == out
            {
                return Err(invalid());
            }
            let (id, flag) = new_task();
            let flight = Arc::new(Flight {
                project: Arc::downgrade(p),
                launch: s.launch(),
                scope: id,
                targets: root.targets,
                pipe,
                out,
                observer: OnceLock::new(),
                first: OnceLock::new(),
                signals: AtomicU8::new(0),
            });
            root.flight = Some(flight.clone());
            (
                id,
                flag,
                JobPermit::Select(Parent {
                    flight,
                    phase: Phase::Queued,
                }),
            )
        } else {
            let [input, gate] = values.as_slice() else {
                return Err(invalid());
            };
            let input = handle_id(input, "Channel").ok_or_else(invalid)?;
            let gate = handle_id(gate, "Channel").ok_or_else(invalid)?;
            let worker = (function.module, function.name.clone());
            if input == gate || !scope_handoff_available(gate) {
                return Err(invalid());
            }
            if expr.id == s.trigger() {
                let root = self.select_root.as_mut().ok_or_else(invalid)?;
                let active = root
                    .flight
                    .as_ref()
                    .and_then(|f| f.selected())
                    .ok_or_else(invalid)?;
                if !root.marked
                    || root.fire.is_some()
                    || root.fired
                    || root.gates[active] != Some(gate)
                    || !scope_handoff_available(input)
                    || root.gates.contains(&Some(input))
                    || root.seed == Some(input)
                {
                    return Err(invalid());
                }
                root.fire = Some(input);
                // Only the trigger now owns this release. A failed entry
                // must wake its selected target, not the unselected one.
                root.gates[active] = None;
                let (id, flag) = new_task();
                (
                    id,
                    flag,
                    JobPermit::Gated(typed_drain::ReadyGuard::release(input, gate, id, worker)),
                )
            } else {
                let i = s
                    .targets()
                    .iter()
                    .position(|t| *t == expr.id)
                    .ok_or_else(invalid)?;
                if i == 0 {
                    if self.select_root.is_some() || !builtins::fresh_scope_channel(input, 3) {
                        return Err(invalid());
                    }
                    if !pool.can_dispatch_select() {
                        return Err(RuntimeError::new(
                            module,
                            span,
                            "scoped select needs four live workers",
                        ));
                    }
                    let mut root = Box::<Root>::default();
                    root.ready = input;
                    self.select_root = Some(root);
                }
                let root = self.select_root.as_mut().ok_or_else(invalid)?;
                if root.ready != input
                    || root.gates.contains(&Some(gate))
                    || root.targets.iter().position(|&id| id == 0) != Some(i)
                    || !matches!(args,[_,e] if e.id==s.gates()[i])
                {
                    return Err(invalid());
                }
                let (id, flag) = new_task();
                root.targets[i] = id;
                root.gates[i] = Some(gate);
                (
                    id,
                    flag,
                    JobPermit::FailureGate(typed_drain::ReadyGuard::new(input, gate, id, worker)),
                )
            }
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
                "could not dispatch checked select work",
            ));
        }
        Ok(builtins::task_object(id))
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
impl Parent {
    pub(crate) fn inspect_after_send(
        &self,
    ) -> impl FnOnce() -> ([i64; 3], i64, Option<i64>) + Send + 'static {
        let flight = self.flight.clone();
        move || (flight.targets, flight.scope, flight.observer.get().copied())
    }
}
