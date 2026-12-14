//! Private, checked two-observer path. The callback owns one unpublished
//! task at a time. The root owns only the two unreleased gate obligations.
use super::typed_drain::Pending;
use super::*;
use wang_core::ir::{AsyncFailure, AsyncOutput};

impl AotCompiler<'_> {
    pub(super) fn fail_after_handoff(
        &mut self,
        b: &mut FunctionBuilder,
        state: &FnState,
        reason: &str,
    ) -> Result<(), String> {
        // A recoverable root records its first cause before waking workers.
        // Standalone wang_fail does not return, so cleanup must precede it.
        if self.test_mode
            && matches!(
                state.drain,
                Some(Pending::Pair { .. } | Pending::Selection { .. })
            )
        {
            self.emit_fail(b, reason)?;
            self.close_drain_gate(b, state);
            Ok(())
        } else {
            self.close_drain_gate(b, state);
            self.emit_fail(b, reason)
        }
    }

    pub(super) fn bind_sibling_entry(
        &mut self,
        b: &mut FunctionBuilder,
        scope: &str,
        context: Value,
    ) -> Result<(), String> {
        let pair = self
            .program
            .async_failure_for(scope)
            .filter(|f| f.scope_key() == scope && f.matches(self.program))
            .ok_or("invalid sibling entry proof")?;
        let permit = typed_scope::Launch::sibling(pair);
        let thunk = self.task_entry_thunk(pair.sibling_key(), Some(&permit))?;
        let thunk = self.module.declare_func_in_func(thunk, b.func);
        let address = b
            .ins()
            .func_addr(self.module.target_config().pointer_type(), thunk);
        b.ins().store(
            MemFlagsData::trusted(),
            address,
            context,
            typed_scope::SIBLING_ENTRY,
        );
        Ok(())
    }

    // Never trap the whole process on the sender's failed admission.
    // The worker epilogue settles any unpublished child and closes the
    // transport, leaving its already committed prefix readable.
    pub(super) fn require_pair_commit(
        b: &mut FunctionBuilder,
        state: &FnState,
        value: Value,
    ) -> Result<(), String> {
        let exit = state.cancel_block.ok_or("missing paired sender exit")?;
        let ok = b.create_block();
        let failed = b.ins().icmp_imm_s(IntCC::Equal, value, 0);
        b.ins().brif(failed, exit, &[], ok, &[]);
        b.switch_to_block(ok);
        Ok(())
    }

    pub(super) fn emit_failure_call(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        source: &Expr,
        plan: Call<'_>,
        pair: &AsyncFailure,
    ) -> Result<Value, String> {
        if !pair.matches(self.program) {
            return Err("invalid paired scope proof".into());
        }
        let id = source.id;
        let args = plan.arguments();
        if let Some(index) = pair.sends().iter().position(|&send| send == id) {
            let (
                CallTarget::BuiltinMethod {
                    name: "Send",
                    receiver,
                },
                [operand],
            ) = (plan.target, args)
            else {
                return Err("invalid paired publication".into());
            };
            if !matches!(state.drain.take(), Some(Pending::Publish(site)) if site == id)
                || !pair.matches_delivery(id, receiver.id, operand.id)
            {
                return Err("unproved or repeated paired publication".into());
            }
            let channel = self.expr(b, state, receiver)?;
            state.drain = Some(Pending::Start(operand.id));
            let observation = self.expr(b, state, operand)?;
            if state.drain.is_some() {
                return Err("missing paired child start".into());
            }
            let sent = self
                .call_runtime(b, self.runtime.channel_send, &[channel, observation])
                .ok_or("missing paired Send result")?;
            Self::require_pair_commit(b, state, sent)?;
            if index == 0 {
                state.drain = Some(Pending::Publish(pair.sends()[1]));
            }
            return Ok(sent);
        }
        if id == pair.parent_start() || id == pair.sibling_launch() || id == pair.leaf_start() {
            if !matches!(state.drain.take(), Some(Pending::Start(site)) if site == id)
                || state.unit_delivery.is_some()
            {
                return Err("unbound paired start".into());
            }
            if id == pair.sibling_launch() {
                let permit = typed_scope::Launch::checked(self.program, source, plan)?;
                return self.emit_task_spawn(
                    b,
                    state,
                    pair.sibling_key(),
                    &args[1..],
                    None,
                    TaskLaunch::Handoff(permit),
                );
            }
            let CallTarget::Function {
                module,
                name,
                is_extern: false,
            } = plan.target
            else {
                return Err("expected a direct paired start".into());
            };
            let worker = if id == pair.parent_start() {
                pair.parent_key()
            } else {
                pair.leaf_key()
            };
            if worker != format!("m{module}::{name}")
                || !self
                    .program
                    .async_start(id)
                    .is_some_and(|op| op.target == worker && op.result == AsyncOutput::Unit)
            {
                return Err("incorrect paired worker or result".into());
            }
            return self.emit_resume_target(b, state, worker, args, true, true);
        }

        if id == pair.target_launch() {
            let (CallTarget::Builtin("Task.Launch"), [reference, _, gate]) = (plan.target, args)
            else {
                return Err("invalid failure tree target".into());
            };
            if state.drain.is_some() || gate.id != pair.target_gate() {
                return Err("invalid failure tree gate".into());
            }
            let key = self
                .fn_key_of(reference)
                .ok_or("missing failure tree target")?;
            let target = self.emit_task_spawn(
                b,
                state,
                &key,
                &args[1..],
                None,
                TaskLaunch::DrainTarget {
                    ready_receive: pair.ready_receive(),
                },
            )?;
            let Some(Pending::Root { gate, next }) = state.drain.take() else {
                return Err("missing failure tree gate guard".into());
            };
            state.drain = Some(Pending::Pair {
                gate: Some(gate),
                sibling: None,
                next,
            });
            return Ok(target);
        }
        let Some(Pending::Pair { next, .. }) = &mut state.drain else {
            return Err("missing paired root".into());
        };
        if *next != id {
            return Err("out-of-order paired root operation".into());
        }
        let [first, second] = pair.receives();
        if id == pair.launch() {
            *next = first;
            let permit = typed_scope::Launch::checked(self.program, source, plan)?;
            return self.emit_task_spawn(
                b,
                state,
                pair.scope_key(),
                &args[1..],
                None,
                TaskLaunch::Handoff(permit),
            );
        }
        let CallTarget::BuiltinMethod { name, receiver } = plan.target else {
            return Err("invalid paired root channel operation".into());
        };
        let release = id == pair.release() || id == pair.sibling_release();
        if (release && (name != "Send" || args.len() != 1))
            || (!release && (name != "Receive" || !args.is_empty()))
        {
            return Err("incorrect failure tree channel operation".into());
        }
        let channel = self.expr(b, state, receiver)?;
        let result = self.channel_method(b, state, name, channel, args)?;
        if id == first || id == second {
            self.require_handoff_value(b, state, result, "missing scoped observer")?;
        }
        let Some(Pending::Pair {
            gate,
            sibling,
            next,
        }) = &mut state.drain
        else {
            return Err("lost paired root gate".into());
        };
        if id == pair.ready_receive() {
            // Let the original AssertEq report the primary ready error.
            *next = pair.launch();
        } else if id == first {
            *next = second;
        } else if id == second {
            *next = pair.release();
        } else if id == pair.release() && gate.is_some() && sibling.is_some() {
            *gate = None;
            *next = pair.sibling_release();
        } else if id == pair.sibling_release() && gate.is_none() && sibling.is_some() {
            state.drain = None;
        } else {
            return Err("missing or duplicated release".into());
        }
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
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn unit_failure_private_entries_and_ordered_observers() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_scope_failure.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let scope = &p.functions[&format!("m{}::failure_tree", p.entry)];
    let edge = p.async_failure_for(&scope.key).unwrap();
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
    let root_plan = compiler.call_plan(launch).unwrap();
    let permit = typed_scope::Launch::checked(p, launch, root_plan).unwrap();
    assert!(permit.is_pair() && !permit.is_sibling());
    assert!(compiler.fn_key_of(&root_plan.arguments()[0]).is_none());
    let body = executable_body(p, scope).unwrap().unwrap();
    let [first, second] = body.instructions.as_ref() else {
        panic!("not two sends")
    };
    let [Statement::Evaluate(a), Statement::Evaluate(b)] = [&first.op, &second.op] else {
        panic!("not two evaluations")
    };
    let delivery = compiler.call_plan(b).unwrap();
    let sibling = &delivery.arguments()[0];
    let sibling_plan = compiler.call_plan(sibling).unwrap();
    let linked = typed_scope::Launch::checked(p, sibling, sibling_plan).unwrap();
    assert!(linked.is_sibling() && !linked.is_pair());
    assert!(compiler.fn_key_of(&sibling_plan.arguments()[0]).is_none());
    assert_eq!(edge.sends(), [a.id, b.id]);
    assert!(edge.matches_delivery(b.id, edge.receivers()[1], sibling.id));
    assert!(!edge.matches_delivery(a.id, edge.receivers()[0], sibling.id));
    assert!(typed_scope::Launch::checked(p, launch, sibling_plan).is_err());
    assert!(typed_scope::Launch::checked(p, sibling, root_plan).is_err());
    for (key, valid, wrong) in [
        (edge.scope_key(), &permit, &linked),
        (edge.sibling_key(), &linked, &permit),
    ] {
        let id = compiler.funcs[key].0;
        assert_eq!(
            compiler.module.declarations().get_function_decl(id).linkage,
            Linkage::Local
        );
        assert!(compiler.task_entry_thunk(key, Some(valid)).is_ok());
        assert!(compiler.task_entry_thunk(key, Some(wrong)).is_err());
        assert!(compiler.task_thunk(key).is_err());
    }
    let worker = &p.functions[edge.parent_key()];
    assert!(
        matches!(Pending::entry(p,worker,Some(Some(1))).unwrap(),Some(Pending::Start(id)) if id==edge.leaf_start())
    );
    assert!(Pending::entry(p, worker, Some(Some(2))).is_err());
    let plan = p.continuation(&worker.key).unwrap();
    let route = compiler.checked_unit_targets(worker, plan).unwrap();
    assert_eq!(route, (1_i64 << 40) | 0x30000);
    assert_eq!(
        typed_scope::child_marker(true, plan, route).unwrap(),
        route | (1_i64 << 44)
    );
    assert!(typed_scope::child_marker(true, plan, route | (1_i64 << 41)).is_err());
    let mut wrong = plan.clone();
    wrong.sites[0].task_slot = 1;
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
}
