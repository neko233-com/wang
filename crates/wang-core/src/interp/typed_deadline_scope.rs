//! One root-owned service and one separately cancellable activation tree.
//! The report is single-use. The service never enters the callback or frame.
use super::*;
use crate::builtins::{self, handle_id, scope_handoff_available};
use crate::ir::{AsyncLocalDeadline, LocalDeadlineScope, RESUME_SLOTS};
use std::sync::{OnceLock, Weak};

struct Owned {
    id: i64,
    slot: Weak<builtins::TaskSlot>,
}

impl Owned {
    fn new(value: &Value, pool: u64, module: usize, span: Span) -> Result<Self, RuntimeError> {
        let slot = builtins::resume_target(value, pool, module, span)?;
        Ok(Self {
            id: handle_id(value, "Task").expect("checked Task"),
            slot: Arc::downgrade(&slot),
        })
    }

    fn abort<H: Host>(&self, vm: &mut Vm<H>, pool: u64) {
        let value = builtins::task_object(self.id);
        let span = Span::default();
        if builtins::resume_target(&value, pool, 0, span)
            .is_ok_and(|slot| std::ptr::eq(self.slot.as_ptr(), slot.as_ref()))
        {
            let _ = builtins::call_task_method(vm, "Cancel", &value, 0, span);
        }
    }
}

pub(super) struct Root {
    project: Weak<CheckedProject>,
    pool: u64,
    revision: u64,
    service: Owned,
    flight: Option<Arc<Flight>>,
    received: bool,
}

impl Root {
    fn current<H: Host>(&self, vm: &Vm<H>, p: &CheckedProject) -> bool {
        !vm.in_worker
            && vm.current_task.is_none()
            && vm.call_depth == 1
            && self.revision == vm.reload_count
            && std::ptr::eq(self.project.as_ptr(), p)
            && vm
                .scheduler
                .as_ref()
                .is_some_and(|pool| pool.identity() == self.pool)
    }
}

struct Flight {
    project: Weak<CheckedProject>,
    pool: u64,
    launch: ExprId,
    parent: Owned,
    cancel: Weak<TaskCancellation>,
    delay: i64,
    payload: Weak<Mutex<crate::value::Shared>>,
    effects: i64,
    report: i64,
    observer: OnceLock<i64>,
}

impl Flight {
    fn in_pool<H: Host>(&self, vm: &Vm<H>, p: &CheckedProject, s: &LocalDeadlineScope) -> bool {
        self.launch == s.launch()
            && std::ptr::eq(self.project.as_ptr(), p)
            && vm
                .scheduler
                .as_ref()
                .is_some_and(|pool| pool.identity() == self.pool)
    }

    fn owns<H: Host>(&self, vm: &Vm<H>, p: &CheckedProject, s: &LocalDeadlineScope) -> bool {
        self.in_pool(vm, p, s)
            && vm.in_worker
            && vm.current_task == Some(self.parent.id)
            && vm
                .cancel_flag
                .as_ref()
                .is_some_and(|flag| std::ptr::eq(self.cancel.as_ptr(), flag.as_ref()))
    }

    fn matches(&self, slots: &[Option<SendValue>; RESUME_SLOTS]) -> bool {
        matches!(slots,[Some(SendValue::Int(n)),Some(SendValue::Arc(owner)),
            Some(SendValue::Handle{name,id}),None] if *n==self.delay && name=="Channel"
                && *id==self.effects && std::ptr::eq(self.payload.as_ptr(),owner.as_ref()))
    }
}

#[derive(PartialEq, Eq)]
enum Phase {
    Queued,
    Entered,
    Registered,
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
            builtins::abort_scope_handoff(f.parent.id, f.report, f.observer.get().copied());
        }
    }
}

pub(crate) struct Child {
    flight: Arc<Flight>,
    task: Option<i64>,
    started: bool,
}

impl Child {
    pub(super) fn bind_frame(&mut self, id: i64) {
        self.task = Some(id);
    }
}

impl<H: Host> Vm<H> {
    // No Drop callback or process-wide task scan. Only the current main's
    // error path can revoke either root, before the ordinary pending drain.
    pub(super) fn finish_deadline_scope(&mut self, key: &str, failed: bool) {
        let Some(root) = self.deadline_root.take() else {
            return;
        };
        if failed
            && self
                .project
                .as_ref()
                .is_some_and(|p| root.current(self, p) && p.main_key().as_deref() == Some(key))
        {
            if let Some(f) = &root.flight {
                f.parent.abort(self, root.pool);
            }
            root.service.abort(self, root.pool);
        }
    }

    pub(super) fn enter_deadline_parent(
        &mut self,
        p: &CheckedProject,
        key: &str,
        args: &[Value],
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let proof = p
            .async_local_deadline_for(key)
            .and_then(|d| d.scope())
            .filter(|s| s.parent_key() == key);
        if proof.is_none() && self.deadline_parent.is_none() {
            return Ok(());
        }
        let invalid = || RuntimeError::new(module, span, "missing checked deadline parent entry");
        let (mut permit, s) = self.deadline_parent.take().zip(proof).ok_or_else(invalid)?;
        let f = &permit.flight;
        let [Value::Int(n), Value::Arc(owner), effects, report] = args else {
            return Err(invalid());
        };
        if self.call_depth != 0
            || permit.phase != Phase::Queued
            || !f.owns(self, p, s)
            || *n != f.delay
            || !std::ptr::eq(f.payload.as_ptr(), owner.as_ref())
            || handle_id(effects, "Channel") != Some(f.effects)
            || handle_id(report, "Channel") != Some(f.report)
        {
            return Err(invalid());
        }
        self.check_cancelled(module, span)?;
        permit.phase = Phase::Entered;
        self.deadline_parent = Some(permit);
        Ok(())
    }

    pub(super) fn deadline_child_entry(
        &mut self,
        p: &CheckedProject,
        d: &AsyncLocalDeadline,
        slots: &[Option<SendValue>; RESUME_SLOTS],
        module: usize,
        span: Span,
    ) -> Result<Child, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid scoped deadline captures");
        let s = d.scope().ok_or_else(invalid)?;
        let permit = self.deadline_parent.as_ref().ok_or_else(invalid)?;
        let f = &permit.flight;
        if self.call_depth != 1
            || permit.phase != Phase::Entered
            || !f.owns(self, p, s)
            || !f.matches(slots)
            || !scope_handoff_available(f.report)
            || !scope_handoff_available(f.effects)
            || !d.matches(p)
        {
            return Err(invalid());
        }
        self.check_cancelled(module, span)?;
        Ok(Child {
            flight: f.clone(),
            task: None,
            started: false,
        })
    }

    pub(super) fn deadline_registered(&mut self, id: i64) {
        // A failed frame admission also returned a real, linked Task.
        let permit = self
            .deadline_parent
            .as_mut()
            .expect("admitted deadline parent");
        permit.flight.observer.set(id).expect("single child");
        permit.phase = Phase::Registered;
    }

    pub(super) fn check_deadline_child(
        &mut self,
        p: &CheckedProject,
        s: &LocalDeadlineScope,
        slots: &[Option<SendValue>; RESUME_SLOTS],
        start: bool,
    ) -> bool {
        let Some(mut child) = self.deadline_child.take() else {
            return false;
        };
        let Some(id) = child.task else { return false };
        let f = &child.flight;
        if !self.in_worker
            || child.started == start
            || self.current_task != Some(id)
            || !f.in_pool(self, p, s)
            || !f.matches(slots)
            || !builtins::has_active_parent(id, f.parent.id, self.cancel_flag.as_ref())
        {
            return false;
        }
        if start {
            child.started = true;
            self.deadline_child = Some(child);
        }
        true
    }

    pub(crate) fn take_deadline_grant(&mut self) -> Option<ResumePermit> {
        self.deadline_child
            .take()
            .filter(|child| child.started)
            .map(ResumePermit::Deadline)
    }

    pub(super) fn eval_deadline_scope(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let span = expr.span;
        let invalid = || RuntimeError::new(module, span, "invalid checked deadline handoff");
        let p = self.project.clone().ok_or_else(invalid)?;
        let d = p
            .async_local_deadline_site(expr.id)
            .or_else(|| p.async_local_deadline_service(expr.id))
            .ok_or_else(invalid)?;
        let s = d.scope().ok_or_else(invalid)?;
        if !d.matches(&p) || self.call_depth != 1 {
            return Err(invalid());
        }
        if expr.id == s.service() {
            if self.in_worker
                || self.current_task.is_some()
                || self.deadline_root.is_some()
                || !matches!(call.target, CallTarget::Builtin("Task.AfterMs"))
            {
                return Err(invalid());
            }
            let args = self.eval_args(module, scopes, call.operands())?;
            let value = builtins::call_builtin(self, "Task.AfterMs", args, module, span)?;
            let pool = self.scheduler.as_ref().ok_or_else(invalid)?.identity();
            self.deadline_root = Some(Box::new(Root {
                project: Arc::downgrade(&p),
                pool,
                revision: self.reload_count,
                service: Owned::new(&value, pool, module, span)?,
                flight: None,
                received: false,
            }));
            return Ok(value);
        }
        if expr.id == s.send() {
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
            let mut permit = self.deadline_parent.take().ok_or_else(invalid)?;
            let f = &permit.flight;
            if permit.phase != Phase::Registered
                || !f.owns(self, &p, s)
                || receiver.id != s.receiver()
                || operand.id != s.operand()
            {
                return Err(invalid());
            }
            let report = self.eval(module, scopes, receiver)?;
            let task = self.eval(module, scopes, operand)?;
            if handle_id(&report, "Channel") != Some(f.report)
                || !scope_handoff_available(f.report)
                || handle_id(&task, "Task").ok_or_else(invalid)?
                    != *f.observer.get().ok_or_else(invalid)?
            {
                return Err(invalid());
            }
            let result = builtins::call_method(self, "Send", report, vec![task], module, span)?;
            permit.phase = Phase::Published;
            return Ok(result);
        }
        let root = self.deadline_root.as_ref().ok_or_else(invalid)?;
        if !root.current(self, &p) || root.received {
            return Err(invalid());
        }
        if expr.id == s.receive() {
            let f = root.flight.clone().ok_or_else(invalid)?;
            let CallTarget::BuiltinMethod {
                name: "Receive",
                receiver,
            } = call.target
            else {
                return Err(invalid());
            };
            if !call.arguments().is_empty() || !f.in_pool(self, &p, s) {
                return Err(invalid());
            }
            let channel = self.eval(module, scopes, receiver)?;
            if handle_id(&channel, "Channel") != Some(f.report) {
                return Err(invalid());
            }
            let value = builtins::call_method(self, "Receive", channel, vec![], module, span)?;
            if handle_id(&value, "Task").ok_or_else(invalid)?
                != *f.observer.get().ok_or_else(invalid)?
            {
                return Err(invalid());
            }
            self.deadline_root.as_mut().ok_or_else(invalid)?.received = true;
            return Ok(value);
        }
        let (CallTarget::Builtin("Task.LaunchScoped"), [worker, args @ ..]) =
            (call.target, call.arguments())
        else {
            return Err(invalid());
        };
        if expr.id != s.launch() || worker.id != s.worker_ref() || root.flight.is_some() {
            return Err(invalid());
        }
        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        let Value::Fn(function) = self.eval(module, scopes, worker)? else {
            return Err(invalid());
        };
        if format!("m{}::{}", function.module, function.name) != s.parent_key() {
            return Err(invalid());
        }
        let values = self.eval_args(module, scopes, args)?;
        let [Value::Int(n), Value::Arc(owner), output, handoff] = &values[..] else {
            return Err(invalid());
        };
        let report = handle_id(handoff, "Channel").ok_or_else(invalid)?;
        let effects = handle_id(output, "Channel").ok_or_else(invalid)?;
        if report == effects
            || !scope_handoff_available(report)
            || !scope_handoff_available(effects)
            || i32::try_from(*n).is_err()
        {
            return Err(invalid());
        }
        let args = values
            .iter()
            .map(|v| SendValue::from_value(v).map_err(|_| invalid()))
            .collect::<Result<Vec<_>, _>>()?;
        let pool = self.scheduler.clone().ok_or_else(invalid)?;
        self.require_unowned_typed_site(module, span)?;
        let (id, cancel) = builtins::create_task_state(None, None, pool.identity());
        let task = builtins::task_object(id);
        let flight = Arc::new(Flight {
            project: Arc::downgrade(&p),
            pool: pool.identity(),
            launch: s.launch(),
            parent: Owned::new(&task, pool.identity(), module, span)?,
            cancel: Arc::downgrade(&cancel),
            delay: *n,
            payload: Arc::downgrade(owner),
            effects,
            report,
            observer: OnceLock::new(),
        });
        self.deadline_root.as_mut().ok_or_else(invalid)?.flight = Some(flight.clone());
        let permit = JobPermit::Deadline(Parent {
            flight,
            phase: Phase::Queued,
        });
        if !pool.submit_task(
            p,
            function.module,
            function.name.clone(),
            args,
            id,
            cancel,
            false,
            Some(permit),
            None,
        ) {
            return Err(RuntimeError::new(
                module,
                span,
                "could not dispatch deadline parent",
            ));
        }
        Ok(task)
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
impl<H: Host> Vm<H> {
    // Evaluate actual checked main bindings individually, under a scheduler
    // barrier rather than the production Fs gates. An error uses main's
    // Result cleanup path without draining unrelated test-owned work.
    pub(crate) fn probe_deadline_scope(
        &mut self,
        site: ExprId,
        owner: &Arc<Mutex<crate::value::Shared>>,
        effects: &Value,
        report: &Value,
    ) -> Result<i64, RuntimeError> {
        let p = self.project.clone().unwrap();
        let f = Self::run_entry(&p).unwrap();
        let body = executable_body(&p, f).unwrap().unwrap();
        let expr = body
            .instructions
            .iter()
            .find_map(|ins| match &ins.op {
                Statement::Bind { init, .. } if init.id == site => Some(init),
                _ => None,
            })
            .unwrap();
        let mut scopes = vec![HashMap::from([
            ("delay".into(), Value::Int(60000)),
            ("shared".into(), Value::Arc(owner.clone())),
            ("effects".into(), effects.clone()),
            ("report".into(), report.clone()),
        ])];
        self.with_named_call(f, f.module, expr.span, |vm| {
            let result = vm.eval_call(f.module, &mut scopes, expr);
            if result.is_err() {
                vm.finish_deadline_scope(&f.key, true);
            }
            result.map(|value| handle_id(&value, "Task").unwrap())
        })
    }
    pub(crate) fn probe_deadline_links(&self) -> usize {
        self.deadline_root
            .as_ref()
            .and_then(|r| r.flight.as_ref())
            .map_or(0, Arc::strong_count)
    }
}
