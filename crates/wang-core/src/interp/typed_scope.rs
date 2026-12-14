//! A checked call site is not itself authority to start a child. Each
//! invocation carries one permit in its ordinary scheduler job. The certified
//! Send either commits that exact observer or drops the unpublished permit.
use super::*;
use crate::builtins::{handle_id, scope_handoff_available};
use crate::ir::AsyncScope;

impl ScopeSite {
    pub(super) fn matches(self, proof: &AsyncScope) -> bool {
        proof
            .launch(self.launch)
            .is_some_and(|site| site.worker_ref() == self.worker && site.token() == self.token)
    }
}

impl ScopePermit {
    pub(super) fn matches_owner(&self, argument: Option<&Value>) -> bool {
        match (&self.owner, argument) {
            (None, None) => true,
            (Some(expected), Some(Value::Arc(owner))) => {
                std::ptr::eq(expected.as_ptr(), Arc::as_ptr(owner))
            }
            _ => false,
        }
    }
}

impl<H: Host> Vm<H> {
    pub(super) fn launch_scope_parent(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        plan: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let invalid =
            || RuntimeError::new(module, expr.span, "invalid checked scoped parent launch");
        let project = self.project.as_deref().ok_or_else(invalid)?;
        let proof = project
            .async_scope_for_launch(expr.id)
            .ok_or_else(invalid)?;
        let (token, worker, args) = match (plan.target, plan.arguments()) {
            (CallTarget::Builtin("Task.LaunchScoped"), [worker, args @ ..]) => (None, worker, args),
            (CallTarget::Builtin("Task.LaunchWith"), [token, worker, args @ ..]) => {
                (Some(token), worker, args)
            }
            _ => return Err(invalid()),
        };
        let site = ScopeSite {
            launch: expr.id,
            worker: worker.id,
            token: token.map(|e| e.id),
        };
        let Some(Res::FnRef {
            module: owner,
            name,
        }) = project.resolutions.get(worker.id as usize)
        else {
            return Err(invalid());
        };
        if !site.matches(proof)
            || proof.parent_key() != format!("m{owner}::{name}")
            || args.len() != 3 + usize::from(proof.owner_slot().is_some())
            || !proof.matches(project)
        {
            return Err(invalid());
        }
        // LaunchWith owns a real cancellation flag, not a synthetic scoped
        // link or a fourth/fifth positional capture. Preserve argument order.
        let token = token.map(|e| self.eval(module, scopes, e)).transpose()?;
        let function = self.eval(module, scopes, worker)?;
        let args = self.eval_args(module, scopes, args)?;
        self.launch_task_at(
            module,
            function,
            args,
            token,
            site.token.is_none(),
            false,
            expr.span,
            Some(site),
        )
    }

    // Only the inline Send operand or the certified immutable initializer
    // reaches this call. Both use the ordinary current-task drain link.
    fn start_scope_child(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        proof: &AsyncScope,
        permit: &mut ScopePermit,
        start: &Expr,
    ) -> Result<Value, RuntimeError> {
        let invalid =
            || RuntimeError::new(module, start.span, "invalid checked scoped child start");
        let resolution = self.resolution(start.id);
        let child = Call::lower(start, &resolution).ok_or_else(invalid)?;
        let CallTarget::Function {
            module: owner,
            name,
            is_extern: false,
        } = child.target
        else {
            return Err(invalid());
        };
        let [target_id, children, effects] = permit.handles;
        if start.id != proof.start_id()
            || permit.observer.is_some()
            || proof.child_key() != format!("m{owner}::{name}")
            || !scope_handoff_available(children)
        {
            return Err(invalid());
        }
        let values = self.eval_args(module, scopes, child.operands())?;
        let (target, retained, output) = match values.as_slice() {
            [target, output] => (target, None, output),
            [target, retained, output] => (target, Some(retained), output),
            _ => return Err(invalid()),
        };
        if handle_id(target, "Task") != Some(target_id)
            || handle_id(output, "Channel") != Some(effects)
            || !permit.matches_owner(retained)
        {
            return Err(invalid());
        }
        let task = self.launch_frame(
            module,
            Value::fn_ref(owner, name),
            values.into_iter(),
            start.span,
            Some(start.id),
        )?;
        // Capacity refusal still produces a real terminal Failed Task. Its
        // observer must be published just like an admitted continuation.
        permit.observer = Some(handle_id(&task, "Task").ok_or_else(invalid)?);
        Ok(task)
    }

    pub(super) fn eval_scope_handoff(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        plan: Call<'_>,
    ) -> Result<Value, RuntimeError> {
        let invalid =
            || RuntimeError::new(module, expr.span, "invalid checked scoped child handoff");
        let project = self.project.clone().ok_or_else(invalid)?;
        let proof = project
            .async_scope_for_start(expr.id)
            .or_else(|| project.async_scope_for_send(expr.id))
            .ok_or_else(invalid)?;
        let mut permit = self.scope_permit.take().ok_or_else(invalid)?;
        if !permit.entered
            || self.current_task != Some(permit.parent)
            || !permit.site.matches(proof)
            || proof.owner_slot().is_some() != permit.owner.is_some()
        {
            return Err(invalid());
        }
        if expr.id == proof.start_id() {
            // Only the Arc form has a separate let. Normal statement execution
            // binds this value and retains its regular cancellation boundary.
            if permit.owner.is_none() {
                return Err(invalid());
            }
            let task = self.start_scope_child(module, scopes, proof, &mut permit, expr)?;
            self.scope_permit = Some(permit);
            return Ok(task);
        }
        let (
            CallTarget::BuiltinMethod {
                name: "Send",
                receiver,
            },
            [operand],
        ) = (plan.target, plan.arguments())
        else {
            return Err(invalid());
        };
        if !proof.matches_delivery(expr.id, receiver.id, proof.start_id(), operand.id) {
            return Err(invalid());
        }
        let channel = self.eval(module, scopes, receiver)?;
        if handle_id(&channel, "Channel") != Some(permit.handles[1])
            || !scope_handoff_available(permit.handles[1])
        {
            return Err(invalid());
        }
        let task = match (permit.observer, permit.owner.is_some()) {
            // Original inline form evaluates the receiver before the start.
            (None, false) if operand.id == proof.start_id() => {
                self.start_scope_child(module, scopes, proof, &mut permit, operand)?
            }
            (Some(id), true) if matches!(&operand.kind, ExprKind::Ident(_)) => {
                let task = self.eval(module, scopes, operand)?;
                if handle_id(&task, "Task") != Some(id) {
                    return Err(invalid());
                }
                task
            }
            _ => return Err(invalid()),
        };
        let result =
            crate::builtins::call_method(self, "Send", channel, vec![task], module, expr.span)?;
        permit.delivered = true;
        Ok(result)
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 at compile time; run with --ignored"]
fn p01_scoped_arc_driver_preserves_owner_and_live_token() {
    use crate::{
        builtins::probe_task_registry, driver::build_sources, scheduler::Scheduler, BufferHost,
    };
    let source = include_str!("../../tests/support/typed_unit_exercise_scope.wang.txt");
    let p = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let pool = Scheduler::new(2, Arc::default());
    let mut vm = Vm::new(BufferHost::new());
    vm.attach_scheduler(pool.clone());
    vm.load(p.clone(), false).unwrap();
    for (name, args, message) in [
        (
            "exercise_scope",
            vec![Value::Int(2)],
            "requires a checked direct call",
        ),
        ("parent", vec![], "missing checked scoped parent entry"),
    ] {
        let error = vm.run_function(p.entry, name, args).unwrap_err();
        assert!(
            error.iter().any(|e| e.message.contains(message)),
            "{error:?}"
        );
    }
    assert_eq!(probe_task_registry(pool.identity()), (0, 0, 0, 0));
    // The frozen driver itself checks Arc.StrongCount after every drain,
    // no effects under cancellation and an independent external target.
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(
        vm.host().take_out(),
        "parent drained child\nparent woke dormant child\ntoken woke dormant child\n"
    );
    assert_eq!(vm.host().take_err(), "");
    // One external target, one ordinary parent, one child per mode.
    assert_eq!(probe_task_registry(pool.identity()), (0, 9, 0, 0));
}
