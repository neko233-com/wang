//! Only this checked ordinary callback may discard the scheduled child.
//! The permit is bound to one invocation, not to the reusable launch ID.
//! Once admitted, the normal task tree owns the child (never its targets).
use super::*;
use crate::builtins::{self, handle_id};
use crate::ir::{AsyncScheduled, RESUME_SLOTS};

#[derive(PartialEq, Eq)]
enum Phase {
    Queued,
    Entered,
    Registered,
}

pub(crate) struct Parent {
    project: std::sync::Weak<CheckedProject>,
    launch: ExprId,
    scheduler: u64,
    id: i64,
    cancel: Arc<TaskCancellation>,
    handles: [i64; 4],
    phase: Phase,
}

impl Parent {
    fn owns<H: Host>(&self, vm: &Vm<H>, p: &CheckedProject, s: &AsyncScheduled) -> bool {
        vm.in_worker
            && std::ptr::eq(self.project.as_ptr(), p)
            && self.launch == s.launch()
            && vm.current_task == Some(self.id)
            && vm
                .scheduler
                .as_ref()
                .is_some_and(|pool| pool.identity() == self.scheduler)
            && vm
                .cancel_flag
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, &self.cancel))
    }

    pub(super) fn registered(mut self: Box<Self>) {
        self.phase = Phase::Registered;
    }
}

impl Drop for Parent {
    fn drop(&mut self) {
        // A lost callback cannot report success with no descendant.
        if self.phase != Phase::Registered && !self.cancel.is_cancelled() {
            builtins::task_mark_failed(self.id);
        }
    }
}

fn distinct(ids: [i64; 4]) -> Option<[i64; 4]> {
    ids.iter()
        .enumerate()
        .all(|(i, id)| *id > 0 && !ids[..i].contains(id))
        .then_some(ids)
}

fn handles(args: &[Value]) -> Option<[i64; 4]> {
    let [first, left, right, last] = args else {
        return None;
    };
    distinct([
        handle_id(first, "Task")?,
        handle_id(left, "Task")?,
        handle_id(right, "Task")?,
        handle_id(last, "Task")?,
    ])
}

impl<H: Host> Vm<H> {
    pub(super) fn launch_scheduled_parent(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let invalid = || RuntimeError::new(module, expr.span, "invalid scheduled parent launch");
        self.require_committed_effect(PublicationEffect::Worker, module, expr.span)?;
        let p = self.project.clone().ok_or_else(invalid)?;
        let proof = p.async_scheduled_site(expr.id).ok_or_else(invalid)?;
        let [worker, args @ ..] = call.arguments() else {
            return Err(invalid());
        };
        if self.in_worker
            || self.current_task.is_some()
            || self.call_depth != 1
            || expr.id != proof.launch()
            || worker.id != proof.worker_ref()
            || !matches!(call.target, CallTarget::Builtin("Task.Launch"))
            || !proof.matches(&p)
        {
            return Err(invalid());
        }
        let Value::Fn(target) = self.eval(module, scopes, worker)? else {
            return Err(invalid());
        };
        if format!("m{}::{}", target.module, target.name) != proof.parent_key() {
            return Err(invalid());
        }
        let values = self.eval_args(module, scopes, args)?;
        let handles = handles(&values).ok_or_else(invalid)?;
        let pool = self.scheduler.clone().ok_or_else(invalid)?;
        let mut captures = Vec::with_capacity(4);
        for value in &values {
            builtins::resume_target(value, pool.identity(), module, expr.span)?;
            captures.push(SendValue::from_value(value).map_err(|_| invalid())?);
        }
        self.require_unowned_typed_site(module, expr.span)?;
        let (id, cancel) = builtins::create_task_state(None, None, pool.identity());
        let permit = Parent {
            project: Arc::downgrade(&p),
            launch: proof.launch(),
            scheduler: pool.identity(),
            id,
            cancel: cancel.clone(),
            handles,
            phase: Phase::Queued,
        };
        // As for Task.Launch, dispatch refusal yields a real Failed task.
        pool.submit_task(
            p,
            target.module,
            target.name.clone(),
            captures,
            id,
            cancel,
            false,
            Some(JobPermit::Scheduled(Box::new(permit))),
            None,
        );
        Ok(builtins::task_object(id))
    }

    pub(super) fn enter_scheduled_parent(
        &mut self,
        p: &CheckedProject,
        key: &str,
        args: &[Value],
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let proof = p.async_scheduled_for(key).filter(|s| key == s.parent_key());
        if proof.is_none() && self.scheduled_parent.is_none() {
            return Ok(());
        }
        let invalid = || RuntimeError::new(module, span, "missing checked scheduled parent entry");
        let (mut permit, s) = self
            .scheduled_parent
            .take()
            .zip(proof)
            .ok_or_else(invalid)?;
        if self.call_depth != 0
            || permit.phase != Phase::Queued
            || !permit.owns(self, p, s)
            || handles(args) != Some(permit.handles)
        {
            return Err(invalid());
        }
        self.check_cancelled(module, span)?;
        permit.phase = Phase::Entered;
        self.scheduled_parent = Some(permit);
        Ok(())
    }

    pub(super) fn scheduled_frame_entry(
        &mut self,
        p: &CheckedProject,
        key: &str,
        direct: Option<ExprId>,
        slots: &[Option<SendValue>; RESUME_SLOTS],
        module: usize,
        span: Span,
    ) -> Result<Option<Box<Parent>>, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid checked scheduled start");
        let Some(s) = p.async_scheduled_for(key) else {
            return if self.scheduled_parent.is_none() {
                Ok(None)
            } else {
                Err(invalid())
            };
        };
        if key != s.child_key() || self.call_depth != 1 || !s.matches(p) {
            return Err(invalid());
        }
        let id = |i: usize| match &slots[i] {
            Some(SendValue::Handle { name, id }) if name == "Task" => Ok(*id),
            _ => Err(invalid()),
        };
        let captured = distinct([id(0)?, id(1)?, id(2)?, id(3)?]).ok_or_else(invalid)?;
        if direct == Some(s.root_start())
            && !self.in_worker
            && self.current_task.is_none()
            && self.scheduled_parent.is_none()
        {
            return Ok(None);
        }
        let permit = self.scheduled_parent.take().ok_or_else(invalid)?;
        if direct != Some(s.child_start())
            || permit.phase != Phase::Entered
            || !permit.owns(self, p, s)
            || captured != permit.handles
        {
            return Err(invalid());
        }
        self.check_cancelled(module, span)?;
        Ok(Some(permit))
    }

    // Use the original checked launch expression and real dispatch, with
    // four test-controlled subjects rather than four blocking gate threads.
    #[cfg(all(
        test,
        target_os = "windows",
        target_arch = "x86_64",
        target_env = "msvc"
    ))]
    pub(crate) fn probe_scheduled_launch(&mut self, ids: [i64; 4]) -> Result<i64, RuntimeError> {
        let p = self.project.clone().unwrap();
        let f = Self::run_entry(&p).unwrap();
        let body = executable_body(&p, f).unwrap().unwrap();
        let expr = body
            .instructions
            .iter()
            .find_map(|i| match &i.op {
                Statement::Bind { init, .. }
                    if p.async_scheduled_site(init.id)
                        .is_some_and(|s| s.launch() == init.id) =>
                {
                    Some(init)
                }
                _ => None,
            })
            .unwrap();
        let mut scopes = vec![["a", "l", "held", "z"]
            .into_iter()
            .zip(ids)
            .map(|(name, id)| (name.into(), builtins::task_object(id)))
            .collect()];
        let value = self.with_named_call(f, f.module, expr.span, |vm| {
            vm.eval_call(f.module, &mut scopes, expr)
        })?;
        Ok(handle_id(&value, "Task").unwrap())
    }
}
