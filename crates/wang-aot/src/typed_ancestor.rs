//! The second Task is the authenticated immediate owner, not an await
//! dependency or a launch permit. Preserve the actual synchronous Join.
use super::typed_drain::Pending;
use super::*;
use wang_core::ir::{AsyncAncestor, AsyncOutput};

impl AotCompiler<'_> {
    pub(super) fn emit_ancestor_call(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        source: &Expr,
        plan: Call<'_>,
        edge: &AsyncAncestor,
    ) -> Result<Value, String> {
        if !edge.matches(self.program) {
            return Err("invalid checked ancestor proof".into());
        }
        let id = source.id;
        let args = plan.arguments();
        if id == edge.launch() {
            if state.drain.is_some() {
                return Err("duplicate scoped ancestor driver".into());
            }
            let permit = typed_scope::Launch::checked(self.program, source, plan)?;
            let task = self.emit_task_spawn(
                b,
                state,
                edge.scope_key(),
                &args[1..],
                None,
                TaskLaunch::Handoff(permit),
            )?;
            state.drain = Some(Pending::Ancestor(edge.self_send()));
            return Ok(task);
        }
        if !matches!(state.drain.take(), Some(Pending::Ancestor(next)) if next == id) {
            return Err("unbound or out-of-order ancestor operation".into());
        }
        if id == edge.start() {
            let CallTarget::Function {
                module,
                name,
                is_extern: false,
            } = plan.target
            else {
                return Err("expected direct ancestor observer".into());
            };
            let key = edge.child_key();
            if key != format!("m{module}::{name}")
                || args.len() != 3
                || !self
                    .program
                    .async_start(id)
                    .is_some_and(|op| op.target == key && op.result == AsyncOutput::Unit)
            {
                return Err("wrong ancestor observer".into());
            }
            return self.emit_resume_target(b, state, key, args, true, true);
        }
        let CallTarget::BuiltinMethod { name, receiver } = plan.target else {
            return Err("invalid ancestor handoff method".into());
        };
        if id == edge.join() {
            if name != "Join"
                || !args.is_empty()
                || receiver.id != edge.join_receiver()
                || state.unit_delivery.is_some()
            {
                return Err("expected explicit Join after the checked Unit wait".into());
            }
            let parent = self.expr(b, state, receiver)?;
            return self.task_method(b, state, name, parent, args);
        }
        let sending = id == edge.send() || id == edge.self_send();
        if (sending && (name != "Send" || args.len() != 1))
            || (!sending && (name != "Receive" || !args.is_empty()))
        {
            return Err("incorrect ancestor channel operation".into());
        }
        let channel = self.expr(b, state, receiver)?;
        if id == edge.send() {
            let start = &args[0];
            if !edge.matches_delivery(id, receiver.id, start.id) {
                return Err("invalid observer transfer".into());
            }
            state.drain = Some(Pending::Ancestor(edge.start()));
            let child = self.expr(b, state, start)?;
            if state.drain.is_some() {
                return Err("missing checked ancestor start".into());
            }
            let sent = self
                .call_runtime(b, self.runtime.channel_send, &[channel, child])
                .ok_or("missing scoped observer Send result")?;
            Self::require_pair_commit(b, state, sent)?;
            return Ok(sent);
        }
        if id == edge.answer_receive() {
            // Both Tasks already joined. This exclusive producer cannot
            // publish again; a missing response must not hang the driver.
            let count = self
                .call_runtime(b, self.runtime.channel_len, &[channel])
                .ok_or("missing answer length")?;
            self.require_handoff_value(b, state, count, "missing scoped ancestor answer")?;
        }
        let value = self.channel_method(b, state, name, channel, args)?;
        if id == edge.self_send() {
            // On rejection wake only the exact still-blocked self receiver.
            // A successful Send transfers that obligation permanently.
            state.drain = Some(Pending::Root {
                gate: channel,
                next: id,
            });
            self.require_handoff_value(b, state, value, "cannot deliver scoped parent")?;
            state.drain = Some(Pending::Ancestor(edge.receive()));
        } else if id == edge.self_receive() {
            Self::require_pair_commit(b, state, value)?;
            state.drain = Some(Pending::Ancestor(edge.send()));
        } else if id == edge.receive() {
            self.require_handoff_value(b, state, value, "missing scoped child observer")?;
            state.drain = Some(Pending::Ancestor(edge.answer_receive()));
        } else if id != edge.answer_receive() {
            return Err("unexpected ancestor operation".into());
        }
        Ok(value)
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn unit_ancestor_capture_is_not_an_await_or_launch_edge() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_scope_ancestor.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let scope = &p.functions[&format!("m{}::ancestor_parent", p.entry)];
    let edge = p.async_ancestor_for(&scope.key).unwrap();
    assert!(edge.matches(p));
    let driver = &p.functions[edge.driver_key()];
    assert!(p.is_async_driver_call(edge.driver_call(), driver.module, &driver.name));
    let root = executable_body(p, driver).unwrap().unwrap();
    let launch = root
        .instructions
        .iter()
        .find_map(|op| match &op.op {
            Statement::Bind { init, .. } if init.id == edge.launch() => Some(init),
            _ => None,
        })
        .unwrap();
    let call = compiler.call_plan(launch).unwrap();
    let permit = typed_scope::Launch::checked(p, launch, call).unwrap();
    assert!(!permit.is_pair() && !permit.is_sibling() && !permit.tokenized());
    assert!(compiler.fn_key_of(&call.arguments()[0]).is_none());
    assert!(typed_scope::Launch::checked(p, &call.arguments()[0], call).is_err());
    let worker = &p.functions[edge.child_key()];
    for key in [edge.scope_key(), edge.child_key()] {
        let id = compiler.funcs[key].0;
        assert_eq!(
            compiler.module.declarations().get_function_decl(id).linkage,
            Linkage::Local
        );
        assert!(compiler.task_thunk(key).is_err());
    }
    assert!(compiler
        .task_entry_thunk(edge.scope_key(), Some(&permit))
        .is_ok());
    assert!(compiler.task_thunk(edge.scope_key()).is_err());
    assert!(compiler
        .task_entry_thunk(edge.child_key(), Some(&permit))
        .is_err());
    assert!(
        matches!(Pending::entry(p,scope,None).unwrap(),Some(Pending::Ancestor(id)) if id == edge.self_receive())
    );
    assert!(
        matches!(Pending::entry(p,worker,Some(Some(1))).unwrap(),Some(Pending::Ancestor(id)) if id == edge.join())
    );
    assert!(Pending::entry(p, worker, Some(Some(2))).is_err());
    let plan = p.continuation(&worker.key).unwrap();
    let route = compiler.checked_unit_targets(worker, plan).unwrap();
    assert_eq!(route, (1_i64 << 40) | (1_i64 << 41) | 0x30000);
    assert_eq!(
        typed_scope::child_marker(true, plan, route).unwrap(),
        route | (1_i64 << 44)
    );
    assert!(typed_scope::child_marker(true, plan, route ^ (1_i64 << 41)).is_err());
    let mut wrong = plan.clone();
    wrong.sites[0].task_slot = 1;
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
    let mut wrong = plan.clone();
    wrong.unit_await.as_mut().unwrap().operand = edge.join_receiver();
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
}
