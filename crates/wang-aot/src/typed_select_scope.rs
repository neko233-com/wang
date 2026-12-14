//! A private one-place pipe first carries the right Task, then the only
//! committed observer. The acknowledgement travels on a different channel.
use super::typed_drain::Pending;
use super::*;
use wang_core::ir::{AsyncOutput, AsyncSelectScope};

impl AotCompiler<'_> {
    pub(super) fn bind_select_seed(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        key: &str,
        ctx: Value,
    ) -> Result<(), String> {
        let scope = self
            .program
            .async_select_scope_for(key)
            .filter(|s| s.scope_key() == key && s.matches(self.program))
            .ok_or("missing seeded parent")?;
        let Some(Pending::Selection { seed, next, .. }) = &mut state.drain else {
            return Err("missing seed permit".into());
        };
        if *next != scope.ack_receive() {
            return Err("invalid seed order".into());
        }
        let right = seed.take().ok_or("seed already consumed")?;
        // Generated, module-local code identity, not a Wang argument.
        let thunk = self.resume_thunk(scope.child_key())?;
        let thunk = self.module.declare_func_in_func(thunk, b.func);
        let entry = b
            .ins()
            .func_addr(self.module.target_config().pointer_type(), thunk);
        b.ins().store(MemFlagsData::trusted(), right, ctx, 10 * 8);
        b.ins().store(MemFlagsData::trusted(), entry, ctx, 11 * 8);
        Ok(())
    }

    pub(super) fn bind_select_gates(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        index: usize,
        values: &[Value],
    ) -> Result<(), String> {
        let [signal, gate] = values else {
            return Err("invalid selection gate captures".into());
        };
        let Some(Pending::Selection {
            gates, selected, ..
        }) = &mut state.drain
        else {
            return Err("missing selection driver".into());
        };
        if index < 3 && gates[index].is_none() {
            gates[index] = Some(*gate);
        } else if index == 3 && gates[0].is_none() && selected.is_none() {
            gates[0] = Some(*signal); // fire is fresh; ga already settled
            *selected = Some(*gate);
        } else {
            return Err("repeated selection gate".into());
        }
        self.require_handoff_value(b, state, *signal, "missing selection signal")?;
        self.require_handoff_value(b, state, *gate, "missing selection gate")
    }

    fn emit_select_step(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        id: u32,
        plan: Call<'_>,
        s: &AsyncSelectScope,
    ) -> Result<Value, String> {
        if !matches!(state.drain.take(), Some(Pending::SelectStep(expected)) if expected==id)
            || state.unit_delivery.is_some()
        {
            return Err("unbound seeded observer operation".into());
        }
        let args = plan.arguments();
        if id == s.start() {
            let CallTarget::Function {
                module,
                name,
                is_extern: false,
            } = plan.target
            else {
                return Err("expected direct seeded start".into());
            };
            let key = s.child_key();
            if key != format!("m{module}::{name}")
                || args.len() != 4
                || !self
                    .program
                    .async_start(id)
                    .is_some_and(|start| start.target == key && start.result == AsyncOutput::Unit)
            {
                return Err("invalid seeded observer".into());
            }
            return self.emit_resume_target(b, state, key, args, true, true);
        }
        let CallTarget::BuiltinMethod { name, receiver } = plan.target else {
            return Err("expected seeded channel operation".into());
        };
        let channel = self.expr(b, state, receiver)?;
        if id == s.send()
            && name == "Send"
            && args.len() == 1
            && s.matches_delivery(id, receiver.id, args[0].id)
        {
            state.drain = Some(Pending::SelectStep(s.start()));
            let task = self.expr(b, state, &args[0])?;
            if state.drain.is_some() {
                return Err("missing seeded start".into());
            }
            let sent = self
                .call_runtime(b, self.runtime.channel_send, &[channel, task])
                .ok_or("missing seeded publication result")?;
            Self::require_pair_commit(b, state, sent)?;
            state.drain = Some(Pending::SelectStep(s.ack()));
            return Ok(sent);
        }
        if !((id == s.take_seed() && name == "Receive" && args.is_empty())
            || (id == s.ack() && name == "Send" && args.len() == 1)
            || (id == s.marker() && name == "TrySend" && args.len() == 1))
        {
            return Err("invalid seeded observer operation".into());
        }
        let result = self.channel_method(b, state, name, channel, args)?;
        Self::require_pair_commit(b, state, result)?;
        if id == s.take_seed() {
            state.drain = Some(Pending::SelectStep(s.send()));
        }
        Ok(result)
    }

    pub(super) fn emit_select_scope_call(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        source: &Expr,
        plan: Call<'_>,
        s: &AsyncSelectScope,
    ) -> Result<Value, String> {
        if !s.matches(self.program) {
            return Err("invalid scoped selection".into());
        }
        let id = source.id;
        if [s.take_seed(), s.send(), s.start(), s.ack(), s.marker()].contains(&id) {
            return self.emit_select_step(b, state, id, plan, s);
        }
        let [a, l, r] = s.targets();
        let [ar, lr, rr] = s.ready_receives();
        let [ga, gr, gl] = s.releases();
        // Traversal order, not runtime branch order: the root lowers both
        // arms. At the common marker, ga either completed or was cancelled.
        let order = [
            a,
            l,
            r,
            ar,
            lr,
            rr,
            s.seed(),
            s.launch(),
            s.ack_receive(),
            s.receive(),
            ga,
            s.marker_receive(),
            s.trigger(),
            s.fire(),
            gr,
            gl,
        ];
        if id == a && state.drain.is_none() {
            state.drain = Some(Pending::Selection {
                gates: [None; 3],
                seed: None,
                selected: None,
                next: a,
            });
        }
        let Some(Pending::Selection { next, .. }) = &mut state.drain else {
            return Err("missing root selection protocol".into());
        };
        if *next != id {
            return Err("out-of-order root selection".into());
        }
        let index = order
            .iter()
            .position(|&site| site == id)
            .ok_or("unknown root selection operation")?;
        if let Some(&following) = order.get(index + 1) {
            *next = following;
        }
        let args = plan.arguments();
        if index < 3 || id == s.trigger() {
            let (CallTarget::Builtin("Task.Launch"), [reference, _, gate]) = (plan.target, args)
            else {
                return Err("invalid gated task entry".into());
            };
            if index < 3 && s.gates()[index] != gate.id {
                return Err("incorrect selection gate".into());
            }
            let key = self.fn_key_of(reference).ok_or("missing selection task")?;
            return self.emit_task_spawn(
                b,
                state,
                &key,
                &args[1..],
                None,
                TaskLaunch::SelectTarget {
                    index: index.min(3),
                },
            );
        }
        if id == s.launch() {
            let permit = typed_scope::Launch::checked(self.program, source, plan)?;
            return self.emit_task_spawn(
                b,
                state,
                s.scope_key(),
                &args[1..],
                None,
                TaskLaunch::Handoff(permit),
            );
        }
        let CallTarget::BuiltinMethod { name, receiver } = plan.target else {
            return Err("expected root selection channel operation".into());
        };
        let sending = id == s.seed() || id == s.fire() || s.releases().contains(&id);
        if (sending && (name != "Send" || args.len() != 1))
            || (!sending && (name != "Receive" || !args.is_empty()))
        {
            return Err("invalid root selection channel operation".into());
        }
        let channel = self.expr(b, state, receiver)?;
        let result = if id == s.seed() {
            if args[0].id != s.seed_operand() {
                return Err("invalid seed operand".into());
            }
            let value = self.expr(b, state, &args[0])?;
            let Some(Pending::Selection { seed, .. }) = &mut state.drain else {
                return Err("missing seed".into());
            };
            *seed = Some(value);
            self.call_runtime(b, self.runtime.channel_send, &[channel, value])
                .ok_or("missing seed result")?
        } else {
            self.channel_method(b, state, name, channel, args)?
        };
        // The real AssertEq at 10 and 1 owns its first diagnostic. All
        // other operations have no source-level failure check.
        if id != s.ack_receive() && id != s.marker_receive() {
            self.require_handoff_value(b, state, result, "missing selection handoff")?;
        }
        let Some(Pending::Selection {
            gates, selected, ..
        }) = &mut state.drain
        else {
            return Err("lost selection guard".into());
        };
        if id == ga {
            gates[0] = None;
        }
        if id == s.fire() {
            let [_, Some(left), Some(right)] = *gates else {
                return Err("missing selection gates".into());
            };
            let chosen = selected.take().ok_or("missing selected gate")?;
            let takes_left = b.ins().icmp(IntCC::Equal, chosen, left);
            *gates = [Some(b.ins().select(takes_left, right, left)), None, None];
        }
        if id == gl {
            state.drain = None;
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
fn seeded_selection_requires_checked_roles_start_and_ordered_arm() {
    use wang_core::ir::{ResumeEdge, ResumeSlot};
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_branch_scope_race.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let parent = &p.functions[&format!("m{}::parent", p.entry)];
    let proof = p.async_select_scope_for(&parent.key).unwrap();
    assert!(proof.matches(p));
    let main = &p.functions[&format!("m{}::main", p.entry)];
    let root = executable_body(p, main).unwrap().unwrap();
    let Statement::Range { body, .. } = &root.instructions[0].op else {
        panic!("missing scoped race")
    };
    let launch = body
        .instructions
        .iter()
        .find_map(|op| match &op.op {
            Statement::Bind { init, .. } if init.id == proof.launch() => Some(init),
            _ => None,
        })
        .unwrap();
    let call = compiler.call_plan(launch).unwrap();
    let permit = typed_scope::Launch::checked(p, launch, call).unwrap();
    assert!(permit.is_selection() && !permit.tokenized());
    assert!(typed_scope::Launch::checked(p, &call.arguments()[0], call).is_err());
    assert!(compiler
        .task_entry_thunk(proof.scope_key(), Some(&permit))
        .is_ok());
    for key in [proof.scope_key(), proof.child_key()] {
        assert!(compiler.task_thunk(key).is_err());
        assert_eq!(
            compiler
                .module
                .declarations()
                .get_function_decl(compiler.funcs[key].0)
                .linkage,
            Linkage::Local
        );
    }
    assert!(compiler
        .task_entry_thunk(proof.child_key(), Some(&permit))
        .is_err());
    assert!(
        matches!(Pending::entry(p,parent,None).unwrap(),Some(Pending::SelectStep(site)) if site==proof.take_seed())
    );
    let worker = &p.functions[proof.child_key()];
    assert!(
        matches!(Pending::entry(p,worker,Some(Some(1))).unwrap(),Some(Pending::SelectStep(site)) if site==proof.marker())
    );
    assert!(Pending::entry(p, worker, Some(Some(0))).is_err());
    let plan = p.continuation(&worker.key).unwrap();
    let targets = compiler.checked_unit_targets(worker, plan).unwrap();
    assert_eq!(targets, (1_i64 << 40) | (2_i64 << 41) | 0x70024);
    assert_eq!(
        typed_scope::child_marker(true, plan, targets).unwrap(),
        targets | (1_i64 << 44)
    );
    assert!(typed_scope::child_marker(true, plan, targets | (1_i64 << 43)).is_err());
    let mut wrong = plan.clone();
    wrong.sites[0].edge = ResumeEdge::Select {
        branch: 3,
        on_true: plan.sites[2].pc,
        on_false: plan.sites[1].pc,
    };
    assert_eq!(wrong.packed_edges(), plan.packed_edges());
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
    let mut wrong = plan.clone();
    wrong.slots[3] = ResumeSlot::RetainedArc;
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
    let mut wrong = plan.clone();
    wrong.sites[0].outgoing_mask = 7;
    assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
    // Also generate the actual local continuation callbacks, including PC1.
    assert!(compiler.resume_thunk(proof.child_key()).is_ok());
}
