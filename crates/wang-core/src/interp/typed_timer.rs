//! A certified, immutable main-local AfterMs may be claimed once by its
//! observer. No per-Task tag or predicted outcome is added to the runtime.
use super::*;
use crate::builtins::{self, TaskSlot};
use crate::ir::AsyncTimerObserver;
use std::sync::Weak;

pub(super) struct Origin {
    project: Weak<CheckedProject>,
    producer: ExprId,
    start: ExprId,
    scheduler: u64,
    id: i64,
    slot: Weak<TaskSlot>,
}

impl Origin {
    fn belongs_to<H: Host>(&self, vm: &Vm<H>, slot: &Arc<TaskSlot>) -> bool {
        vm.project
            .as_ref()
            .is_some_and(|p| std::ptr::eq(self.project.as_ptr(), p.as_ref()))
            && vm
                .scheduler
                .as_ref()
                .is_some_and(|s| s.identity() == self.scheduler)
            && std::ptr::eq(self.slot.as_ptr(), slot.as_ref())
    }
}

impl<H: Host> Vm<H> {
    pub(super) fn eval_observed_timer(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let invalid = || RuntimeError::new(module, expr.span, "invalid checked timer producer");
        let p = self.project.clone().ok_or_else(invalid)?;
        let proof = p
            .async_timer_observer_producer(expr.id)
            .ok_or_else(invalid)?;
        let start = proof.start_for_producer(expr.id).ok_or_else(invalid)?;
        if self.in_worker
            || self.current_task.is_some()
            || self.call_depth != 1
            || self.timer_origin.is_some()
            || !matches!(call.target, CallTarget::Builtin("Task.AfterMs"))
            || !proof.matches(&p)
        {
            return Err(invalid());
        }
        // Evaluate once, including dynamic operands and ordinary rejection.
        let args = self.eval_args(module, scopes, call.operands())?;
        let value = builtins::call_builtin(self, "Task.AfterMs", args, module, expr.span)?;
        let scheduler = self.scheduler.as_ref().ok_or_else(invalid)?.identity();
        let id = builtins::handle_id(&value, "Task").ok_or_else(invalid)?;
        let slot = builtins::resume_target(&value, scheduler, module, expr.span)?;
        self.timer_origin = Some(Box::new(Origin {
            project: Arc::downgrade(&p),
            producer: expr.id,
            start,
            scheduler,
            id,
            slot: Arc::downgrade(&slot),
        }));
        Ok(value)
    }

    pub(super) fn claim_timer(
        &mut self,
        proof: &AsyncTimerObserver,
        direct: Option<ExprId>,
        captured: &Option<SendValue>,
        slot: Option<&Arc<TaskSlot>>,
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid checked timer observer");
        let p = self.project.as_ref().ok_or_else(invalid)?;
        let origin = self.timer_origin.as_ref().ok_or_else(invalid)?;
        if self.in_worker
            || self.current_task.is_some()
            || self.call_depth != 1
            || direct != Some(origin.start)
            || proof.producer(origin.start) != Some(origin.producer)
            || !proof.matches(p)
            || !matches!(captured,Some(SendValue::Handle{name,id}) if name=="Task" && *id==origin.id)
            || !origin.belongs_to(self, slot.ok_or_else(invalid)?)
        {
            return Err(invalid());
        }
        // Only register_resume may decide Ready, Cancelled or Failed.
        // In particular the timer never becomes a child of its observer.
        self.timer_origin = None;
        Ok(())
    }

    // Explicit teardown, not a Drop callback under an arbitrary lock.
    // A successful claim already cleared this field.
    pub(super) fn clear_unclaimed_timer(&mut self) {
        let Some(origin) = self.timer_origin.take() else {
            return;
        };
        let value = builtins::task_object(origin.id);
        if builtins::resume_target(&value, origin.scheduler, 0, Span::default())
            .is_ok_and(|slot| origin.belongs_to(self, &slot))
        {
            let _ = builtins::call_task_method(self, "Cancel", &value, 0, Span::default());
        }
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
impl<H: Host> Vm<H> {
    // Execute the two unmodified main expressions separately so the harness
    // can put real cancellation on either side of waiter installation.
    pub(crate) fn probe_timer_call(
        &mut self,
        worker: &str,
        discarded: bool,
        captured: Option<i64>,
    ) -> Result<i64, RuntimeError> {
        let p = self.project.clone().unwrap();
        let f = Self::run_entry(&p).unwrap();
        let body = executable_body(&p, f).unwrap().unwrap();
        let (start, producer) = body
            .instructions
            .iter()
            .find_map(|ins| {
                let expr = match &ins.op {
                    Statement::Bind { init, .. } | Statement::Evaluate(init) => init,
                    _ => return None,
                };
                let s = p.async_timer_observer_site(expr.id)?;
                (s.worker_key() == worker && s.discarded(expr.id) == discarded)
                    .then_some((expr, s.producer(expr.id)?))
            })
            .unwrap();
        let (name, source) = body
            .instructions
            .iter()
            .find_map(|ins| match &ins.op {
                Statement::Bind { name, init } if init.id == producer => Some((name, init)),
                _ => None,
            })
            .unwrap();
        let mut scopes = vec![HashMap::new()];
        let expr = if let Some(task) = captured {
            scopes[0].insert(name.clone(), builtins::task_object(task));
            start
        } else {
            source
        };
        self.with_named_call(f, f.module, expr.span, |vm| {
            let result = vm.eval_call(f.module, &mut scopes, expr)?;
            Ok(builtins::handle_id(&result, "Task").unwrap())
        })
    }
}
