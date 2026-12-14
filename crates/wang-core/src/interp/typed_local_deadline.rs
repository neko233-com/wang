//! One main-local rendezvous reused in a fixed sequence of checked starts.
//! A failed frame admission also has a real Task, but **no** notification.
//! Never block main on a missing signal, or manufacture a timeout value.
use super::*;
use crate::builtins;
use crate::ir::AsyncLocalDeadline;
use std::sync::Weak;

pub(super) struct Root {
    project: Weak<CheckedProject>,
    scheduler: u64,
    channel: i64,
    payload: Weak<Mutex<crate::value::Shared>>,
    next: usize,
    pub(super) active: Option<i64>,
}

fn captures(
    slots: &[Option<SendValue>; crate::ir::RESUME_SLOTS],
) -> Option<(i64, &Arc<Mutex<crate::value::Shared>>)> {
    let [Some(SendValue::Int(delay)), Some(SendValue::Handle { name, id }), Some(SendValue::Arc(payload)), None] =
        slots
    else {
        return None;
    };
    (i32::try_from(*delay).is_ok() && name == "Channel" && builtins::scope_handoff_available(*id))
        .then_some((*id, payload))
}

impl<H: Host> Vm<H> {
    pub(super) fn local_deadline_entry(
        &mut self,
        proof: &AsyncLocalDeadline,
        direct: Option<ExprId>,
        slots: &[Option<SendValue>; crate::ir::RESUME_SLOTS],
        module: usize,
        span: Span,
    ) -> Result<Box<Root>, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid checked local deadline start");
        let p = self.project.as_ref().ok_or_else(invalid)?;
        let scheduler = self.scheduler.as_ref().ok_or_else(invalid)?.identity();
        let (channel, payload) = captures(slots).ok_or_else(invalid)?;
        let start = direct.ok_or_else(invalid)?;
        let next = self.local_deadline.as_ref().map_or(0, |root| root.next);
        if self.in_worker
            || self.current_task.is_some()
            || self.call_depth != 1
            || proof.starts().len() != 3
            || proof.root_receives().len() != 3
            || proof.starts().get(next) != Some(&start)
            || !proof.matches(p)
            || self.local_deadline.as_ref().is_some_and(|root| {
                root.active.is_some()
                    || !std::ptr::eq(root.project.as_ptr(), p.as_ref())
                    || scheduler != root.scheduler
                    || channel != root.channel
                    || !std::ptr::eq(root.payload.as_ptr(), payload.as_ref())
            })
        {
            return Err(invalid());
        }
        Ok(self.local_deadline.take().unwrap_or_else(|| {
            Box::new(Root {
                project: Arc::downgrade(p),
                scheduler,
                channel,
                payload: Arc::downgrade(payload),
                next: 0,
                active: None,
            })
        }))
    }

    // PC0 produces a linked child. PC1 consumes register_resume's terminal
    // delivery for that child, *not* a Task loaded from scalar capture 0.
    pub(super) fn local_deadline_worker(
        &mut self,
        p: &CheckedProject,
        key: &str,
        producer: ExprId,
        slots: &[Option<SendValue>; crate::ir::RESUME_SLOTS],
        start: bool,
    ) -> bool {
        let Some(d) = p.async_local_deadline_for(key) else {
            return false;
        };
        if !crate::ir::TYPED_ASYNC_ENABLED
            || !self.in_worker
            || self.current_task.is_none()
            || d.producer() != producer
            || !d.matches(p)
        {
            return false;
        }
        match d.scope() {
            Some(s) => self.check_deadline_child(p, s, slots, start),
            None => self.deadline_child.is_none() && captures(slots).is_some(),
        }
    }

    pub(super) fn receive_local_deadline(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        call: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let span = expr.span;
        let invalid = || RuntimeError::new(module, span, "invalid checked local deadline signal");
        let CallTarget::BuiltinMethod {
            name: "Receive",
            receiver,
        } = call.target
        else {
            return Err(invalid());
        };
        let p = self.project.clone().ok_or_else(invalid)?;
        let proof = p.async_local_deadline_site(expr.id).ok_or_else(invalid)?;
        let channel = self.eval(module, scopes, receiver)?;
        let root = self.local_deadline.as_ref().ok_or_else(invalid)?;
        let task = root.active.ok_or_else(invalid)?;
        if self.in_worker
            || self.current_task.is_some()
            || self.call_depth != 1
            || !call.arguments().is_empty()
            || !proof.matches(&p)
            || proof.root_receives().get(root.next) != Some(&expr.id)
            || !std::ptr::eq(root.project.as_ptr(), p.as_ref())
            || self.scheduler.as_ref().map(|s| s.identity()) != Some(root.scheduler)
            || builtins::handle_id(&channel, "Channel") != Some(root.channel)
            || !matches!(
                builtins::call_task_method(
                    self,
                    "IsDone",
                    &builtins::task_object(task),
                    module,
                    span
                )?,
                Value::Bool(true)
            )
        {
            return Err(invalid());
        }
        // Only this certified source has already joined the sole sender.
        // A real failed deadline can still leave its actual branch's -1.
        let value = builtins::call_method(self, "TryReceive", channel, vec![], module, span)?;
        if !matches!(value, Value::Int(_)) {
            return Err(RuntimeError::new(
                module,
                span,
                "local deadline finished without a signal",
            ));
        }
        let root = self.local_deadline.as_mut().ok_or_else(invalid)?;
        root.active = None;
        root.next += 1;
        Ok(value)
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
impl<H: Host> Vm<H> {
    // Evaluate the exact bound start or nested Receive from the frozen
    // fixture. Scheduler barriers replace the blocking host Join in tests.
    pub(crate) fn probe_local_deadline(
        &mut self,
        index: usize,
        receive: bool,
        channel: &Value,
        payload: &Arc<Mutex<crate::value::Shared>>,
    ) -> Result<i64, RuntimeError> {
        let p = self.project.clone().unwrap();
        let f = Self::run_entry(&p).unwrap();
        let body = executable_body(&p, f).unwrap().unwrap();
        let d = p.async_local_deadline_for("m0::activate").unwrap();
        let expr = body
            .instructions
            .iter()
            .find_map(|ins| match &ins.op {
                Statement::Bind { init, .. } if !receive && init.id == d.starts()[index] => {
                    Some(init)
                }
                Statement::Evaluate(Expr {
                    kind: ExprKind::Call { args, .. },
                    ..
                }) if receive => args.iter().find(|e| e.id == d.root_receives()[index]),
                _ => None,
            })
            .unwrap();
        let mut scopes = vec![HashMap::from([
            ("signals".into(), channel.clone()),
            ("payload".into(), Value::Arc(payload.clone())),
            ("immediate".into(), Value::Int(0)),
            ("positive".into(), Value::Int(40)),
            ("invalid".into(), Value::Int(60001)),
        ])];
        self.with_named_call(f, f.module, expr.span, |vm| {
            let result = vm.eval_call(f.module, &mut scopes, expr)?;
            if receive {
                let Value::Int(n) = result else {
                    panic!("non-integer signal")
                };
                Ok(n)
            } else {
                Ok(builtins::handle_id(&result, "Task").unwrap())
            }
        })
    }
}
