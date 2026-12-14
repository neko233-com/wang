//! One linked deadline per activation. PC0 and PC1 share the existing
//! frame but have disjoint control languages. No captured Task selector.
use super::typed_drain::Pending;
use super::*;
use wang_core::ir::{
    AsyncOutput, ContinuationPlan, LocalDeadlineScope, ResumeEdge, ResumePc, ResumeRegion,
    ResumeSlot, RESUME_PRODUCED_DEADLINE,
};
use wang_core::types::IntTy;

const ADMISSION: i64 = RESUME_PRODUCED_DEADLINE | typed_unit::UNIT_FLAG;

// The thunk has already peeled off release-only control 2. Compare the
// entire word here, before narrowing the control to the body's byte.
pub(super) fn valid_control(b: &mut FunctionBuilder, pc: Value, control: Value) -> Value {
    let start = b.ins().icmp_imm_s(IntCC::Equal, pc, 0);
    let initial = b.ins().icmp_imm_s(IntCC::Equal, control, 0);
    let produce = b.ins().band(start, initial);
    let resume = b.ins().icmp_imm_s(IntCC::Equal, pc, 1);
    let terminal = typed_unit::valid_control(b, control);
    let consume = b.ins().band(resume, terminal);
    b.ins().bor(produce, consume)
}

pub(super) fn targets(
    p: &CheckedProject,
    worker: &FnDef,
    plan: &ContinuationPlan,
) -> Result<i64, String> {
    let d = p
        .async_local_deadline_for(&worker.key)
        .ok_or("missing local deadline proof")?;
    let [site] = &plan.sites[..] else {
        return Err("expected one local deadline wait".into());
    };
    let start = plan
        .deadline_start
        .as_ref()
        .ok_or("missing local deadline producer")?;
    let step = plan
        .unit_site(ResumePc::FIRST)
        .ok_or("missing local deadline step")?;
    let body = executable_body(p, worker)
        .map_err(|e| e.to_string())?
        .ok_or("missing local deadline body")?;
    let i64_ty = Type::Int(IntTy::I64);
    use ResumeSlot::{Channel, RetainedArc, Scalar};
    let owner = if let Some(scope) = d.scope() {
        matches!(&worker.params[..],
            [(_, Type::Int(IntTy::I32)), (_, Type::Arc(v)), (_, Type::Channel(t))]
            if **t == i64_ty && **v == i64_ty)
            && plan.slots == [Scalar, RetainedArc, Channel]
            && d.signals().len() == 1
            && d.starts().is_empty()
            && d.root_joins().is_empty()
            && d.root_receives().is_empty()
            && p.async_local_deadline_service(scope.service()) == Some(d)
            && p.async_local_deadline_site(scope.service()).is_none()
            && scope.service() != start.producer
    } else {
        matches!(&worker.params[..],
            [(_, Type::Int(IntTy::I32)), (_, Type::Channel(t)), (_, Type::Arc(v))]
            if **t == i64_ty && **v == i64_ty)
            && plan.slots == [Scalar, Channel, RetainedArc]
            && d.signals().len() == 2
            && d.starts().len() == 3
            && d.root_joins().len() == 3
            && d.root_receives().len() == 3
    };
    if d.worker_key() != worker.key
        || !d.matches(p)
        || !owner
        || plan.child_start.is_some()
        || plan.counted_loop.is_some()
        || !plan.spills.is_empty()
        || start.producer != d.producer()
        || start.binding != step.binding
        || !matches!(start.prefix(body), Some([_]))
        || start.delay(body).is_none()
        || site.pc != ResumePc::FIRST
        || site.task_slot != 0
        || site.edge != ResumeEdge::Stop
        || site.region != ResumeRegion::ROOT
        || site.alternate_task.is_some()
        || site.await_id != d.await_id()
        || step.await_id != site.await_id
        || step.operand != d.operand()
        || !matches!(site.instructions(body), Some([_, _, _]))
        || site.incoming_mask != 0
        || site.new_spill_mask != 0
        || site.writeback_mask != 0
        || site.outgoing_mask != 0
        || plan.packed_targets() != RESUME_PRODUCED_DEADLINE
        || plan.packed_edges() != 0
    {
        return Err("invalid local deadline production or resume".into());
    }
    Ok(ADMISSION)
}

pub(super) fn is_scoped(p: &CheckedProject, key: &str) -> bool {
    p.async_local_deadline_for(key)
        .is_some_and(|d| d.scope().is_some())
}

// This is only called while lowering the private callback. The checker
// authenticates the two instructions and all four expression identities.
// Publish the result of the one start, never re-evaluate the operand.
pub(super) fn handoff<'a>(
    p: &'a CheckedProject,
    state: &mut FnState,
    parent: &FnDef,
    body: &'a Body,
) -> Result<(&'a Expr, &'a Expr, &'a str), String> {
    let d = p
        .async_local_deadline_for(&parent.key)
        .ok_or("missing owned deadline")?;
    let s = d.scope().ok_or("missing deadline owner")?;
    let (send, receiver, start, operand) = s.handoff(body).ok_or("invalid deadline handoff")?;
    if s.parent_key() != parent.key
        || !d.matches(p)
        || operand.id == start.id
        || state.drain.is_some()
        || state.unit_delivery.is_some()
        || p.async_local_deadline_site(start.id) != Some(d)
        || p.async_local_deadline_site(send.id) != Some(d)
    {
        return Err("invalid local deadline callback".into());
    }
    state.drain = Some(Pending::LocalStart(start.id));
    Ok((receiver, start, d.worker_key()))
}

// Only a complete activation binding can mint this compile-time permit.
// The worker-local AfterMs is not an async_start or a captured handle.
pub(super) fn authorize_statement(
    p: &CheckedProject,
    state: &mut FnState,
    stmt: &Statement,
) -> Result<(), String> {
    let Statement::Bind { init, .. } = stmt else {
        return Ok(());
    };
    let Some(d) = p
        .async_local_deadline_site(init.id)
        .filter(|d| d.is_direct_start(init.id))
    else {
        return Ok(());
    };
    if state.drain.is_some()
        || state.unit_delivery.is_some()
        || !p
            .async_start(init.id)
            .is_some_and(|op| op.target == d.worker_key() && op.result == AsyncOutput::Unit)
    {
        return Err("unexpected local deadline start".into());
    }
    state.drain = Some(Pending::LocalStart(init.id));
    Ok(())
}

pub(super) struct Due {
    join: u32,
    receipt: u32,
}

impl Due {
    pub(super) fn expect_join(self, state: &mut FnState, task: Value, channel: Value) {
        state.drain = Some(Pending::LocalJoin {
            join: self.join,
            receipt: self.receipt,
            task,
            channel,
        });
    }
}

pub(super) fn consume(
    p: &CheckedProject,
    state: &mut FnState,
    key: &str,
    scoped: bool,
    targets: i64,
) -> Result<Option<Due>, String> {
    let Some(d) = p.async_local_deadline_for(key) else {
        return Ok(None);
    };
    let Some(Pending::LocalStart(id)) = state.drain.take() else {
        return Err("missing local deadline activation binding".into());
    };
    if targets != ADMISSION || key != d.worker_key() || !d.matches(p) {
        return Err("invalid local deadline activation".into());
    }
    if let Some(s) = d.scope() {
        if !scoped || s.child_start() != id || d.is_direct_start(id) {
            return Err("missing scoped deadline start authority".into());
        }
        // A scope publishes a Task, not an effect to read after Join.
        return Ok(None);
    }
    let i = d
        .starts()
        .iter()
        .position(|&start| start == id)
        .ok_or("wrong local deadline site")?;
    if scoped || !d.is_direct_start(id) {
        return Err("invalid local deadline owner".into());
    }
    Ok(Some(Due {
        join: *d.root_joins().get(i).ok_or("missing activation Join")?,
        receipt: *d
            .root_receives()
            .get(i)
            .ok_or("missing activation receipt")?,
    }))
}

impl AotCompiler<'_> {
    pub(super) fn bind_deadline_report(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        key: &str,
        ctx: Value,
        values: &[Value],
    ) -> Result<(), String> {
        let d = self
            .program
            .async_local_deadline_for(key)
            .filter(|d| d.matches(self.program))
            .ok_or("invalid deadline parent")?;
        let s = d.scope().ok_or("missing deadline scope")?;
        let [_, _, _, report] = values else {
            return Err("invalid deadline owner slots".into());
        };
        if key != s.parent_key() || state.drain.is_some() {
            return Err("unexpected deadline report".into());
        }
        self.bind_scope_child_entry(b, d.worker_key(), ctx)?;
        state.drain = Some(Pending::LocalReport(s.receive(), *report));
        Ok(())
    }

    pub(super) fn emit_deadline_owner_call(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        source: &Expr,
        plan: Call<'_>,
        scope: &LocalDeadlineScope,
    ) -> Result<Value, String> {
        let args = plan.arguments();
        if source.id == scope.launch() {
            let permit = typed_scope::Launch::checked(self.program, source, plan)?;
            return self.emit_task_spawn(
                b,
                state,
                scope.parent_key(),
                &args[1..],
                None,
                TaskLaunch::Handoff(permit),
            );
        }
        let (
            CallTarget::BuiltinMethod {
                name: "Receive",
                receiver,
            },
            [],
        ) = (plan.target, args)
        else {
            return Err("invalid deadline report receipt".into());
        };
        let Some(Pending::LocalReport(expected, report)) = state.drain.take() else {
            return Err("missing deadline report launch".into());
        };
        if expected != source.id || scope.receive() != source.id {
            return Err("unrelated deadline receipt".into());
        }
        let actual = self.expr(b, state, receiver)?;
        let same = b.ins().icmp(IntCC::Equal, report, actual);
        self.require_handoff_value(b, state, same, "wrong deadline report channel")?;
        let task = self.channel_method(b, state, "Receive", actual, args)?;
        self.require_handoff_value(
            b,
            state,
            task,
            "deadline owner did not publish an activation",
        )?;
        Ok(task)
    }

    // Both checks are at exclusive points: before starting the sole writer,
    // then after its Join, with no other reader and no Close in the proof.
    pub(super) fn check_deadline_signal(
        &mut self,
        b: &mut FunctionBuilder,
        state: &FnState,
        channel: Value,
        after_join: bool,
    ) -> Result<(), String> {
        let cap = self
            .call_runtime(b, self.runtime.channel_capacity, &[channel])
            .ok_or("missing local deadline capacity")?;
        let len = self
            .call_runtime(b, self.runtime.channel_len, &[channel])
            .ok_or("missing local deadline signal count")?;
        let closed = self
            .call_runtime(b, self.runtime.channel_closed, &[channel])
            .ok_or("missing local deadline channel state")?;
        let single = b.ins().icmp_imm_s(IntCC::Equal, cap, 1);
        let expected = b.ins().icmp_imm_s(IntCC::Equal, len, i64::from(after_join));
        let open = b.ins().icmp_imm_s(IntCC::Equal, closed, 0);
        let ok = b.ins().band(single, expected);
        let ok = b.ins().band(ok, open);
        let reason = if after_join {
            "missing local deadline signal"
        } else {
            "invalid local deadline signal channel"
        };
        self.require_handoff_value(b, state, ok, reason)
    }

    pub(super) fn check_deadline_receipt(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        id: u32,
        name: &str,
        receiver: Value,
        args: &[Expr],
    ) -> Result<(), String> {
        if let Some(Pending::LocalJoin {
            join,
            receipt,
            task,
            channel,
        }) = state.drain
        {
            if id == join {
                if name != "Join" || !args.is_empty() {
                    return Err("wrong local deadline Join".into());
                }
                let same = b.ins().icmp(IntCC::Equal, receiver, task);
                self.require_handoff_value(b, state, same, "wrong local deadline task")?;
                state.drain = Some(Pending::LocalReceive(receipt, channel));
                return Ok(());
            }
        }
        if !self
            .program
            .async_local_deadline_site(id)
            .is_some_and(|d| d.root_receives().contains(&id))
        {
            return Ok(());
        }
        let Some(Pending::LocalReceive(receipt, channel)) = state.drain.take() else {
            return Err("local deadline receipt without its Join".into());
        };
        if name != "Receive" || id != receipt || !args.is_empty() {
            return Err("wrong local deadline receipt".into());
        }
        let same = b.ins().icmp(IntCC::Equal, receiver, channel);
        self.require_handoff_value(b, state, same, "wrong local deadline channel")?;
        // Failed can also mean that the activation never entered PC0.
        // Never wait on an empty slot or synthesize the user's -1.
        self.check_deadline_signal(b, state, channel, true)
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
fn produced_unit_deadline_requires_its_prologue_and_joined_receipt() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_local_deadline.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let worker = &p.functions[&format!("m{}::activate", p.entry)];
    let key = &worker.key;
    let d = p.async_local_deadline_for(key).unwrap();
    let plan = p.continuation(key).unwrap();
    assert_eq!(plan.packed_targets(), 1 << 38);
    assert_eq!(
        compiler.checked_unit_targets(worker, plan).unwrap(),
        (1 << 38) | (1 << 40)
    );
    assert!(compiler.task_thunk(key).is_err());
    assert_eq!(
        compiler
            .module
            .declarations()
            .get_function_decl(compiler.funcs[key].0)
            .linkage,
        Linkage::Local
    );
    let mut bad = plan.clone();
    bad.slots.swap(1, 2);
    assert!(targets(p, worker, &bad).is_err());
    let mut bad = plan.clone();
    bad.sites[0].outgoing_mask = 1;
    assert!(targets(p, worker, &bad).is_err());
    let mut bad = plan.clone();
    bad.deadline_start = None;
    assert!(targets(p, worker, &bad).is_err());
    let main = &p.functions[&format!("m{}::main", p.entry)];
    let body = executable_body(p, main).unwrap().unwrap();
    let mut seen = 0;
    for op in &body.instructions {
        let Statement::Bind { init, .. } = &op.op else {
            continue;
        };
        if !d.is_direct_start(init.id) {
            continue;
        }
        let mut state = FnState::new();
        assert!(consume(p, &mut state, key, false, ADMISSION).is_err());
        for (scoped, route) in [
            (true, ADMISSION),
            (false, RESUME_PRODUCED_DEADLINE),
            (false, ADMISSION | (1 << 44)),
        ] {
            authorize_statement(p, &mut state, &op.op).unwrap();
            assert!(consume(p, &mut state, key, scoped, route).is_err());
        }
        authorize_statement(p, &mut state, &op.op).unwrap();
        let due = consume(p, &mut state, key, false, ADMISSION)
            .unwrap()
            .unwrap();
        assert_eq!(due.join, d.root_joins()[seen]);
        assert_eq!(due.receipt, d.root_receives()[seen]);
        assert!(consume(p, &mut state, key, false, ADMISSION).is_err());
        seen += 1;
    }
    assert_eq!(seen, 3);
    // A Failed activation can lack a signal entirely. Verify that all
    // three guarded receipts reach the native image, not just the starts.
    let object = compiler.compile().unwrap().0;
    for diagnostic in [
        "wrong local deadline task",
        "wrong local deadline channel",
        "missing local deadline signal",
    ] {
        assert!(object
            .windows(diagnostic.len())
            .any(|w| w == diagnostic.as_bytes()));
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
fn scoped_deadline_requires_the_parent_and_a_single_bound_activation() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_local_deadline_workers.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let parent = &p.functions[&format!("m{}::scene", p.entry)];
    let d = p.async_local_deadline_for(&parent.key).unwrap();
    let scope = d.scope().unwrap();
    let child = d.worker_key();
    assert_ne!(scope.service(), d.producer());
    assert_eq!(p.async_local_deadline_service(scope.service()), Some(d));
    assert!(p.async_local_deadline_site(scope.service()).is_none());
    assert_ne!(scope.report(), d.channel());
    let main = &p.functions[&format!("m{}::main", p.entry)];
    let body = executable_body(p, main).unwrap().unwrap();
    let site = body
        .instructions
        .iter()
        .find_map(|instruction| match &instruction.op {
            Statement::Bind { init, .. } if init.id == scope.launch() => Some(init),
            _ => None,
        })
        .unwrap();
    let call = compiler.call_plan(site).unwrap();
    let permit = typed_scope::Launch::checked(p, site, call).unwrap();
    assert!(permit.is_local_deadline() && !permit.tokenized());
    assert!(typed_scope::Launch::checked(p, &call.arguments()[0], call).is_err());
    assert!(compiler
        .task_entry_thunk(&parent.key, Some(&permit))
        .is_ok());
    assert!(compiler.task_entry_thunk(child, Some(&permit)).is_err());
    for key in [parent.key.as_str(), child] {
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

    let worker = &p.functions[child];
    let plan = p.continuation(child).unwrap();
    assert_eq!(
        compiler.checked_unit_targets(worker, plan).unwrap(),
        ADMISSION
    );
    assert_eq!(
        typed_scope::child_marker(true, plan, ADMISSION).unwrap(),
        ADMISSION | (1 << 44)
    );
    assert!(typed_scope::child_marker(true, plan, ADMISSION | (1 << 44)).is_err());
    assert!(typed_scope::child_marker(false, plan, ADMISSION).is_err());
    let mut bad = plan.clone();
    bad.slots.swap(1, 2);
    assert!(targets(p, worker, &bad).is_err());
    let mut bad = plan.clone();
    bad.deadline_start.as_mut().unwrap().producer = scope.service();
    assert!(targets(p, worker, &bad).is_err());

    let body = executable_body(p, parent).unwrap().unwrap();
    let mut state = FnState::new();
    // An ordinary binding must not authorize the scoped call.
    authorize_statement(p, &mut state, &body.instructions[0].op).unwrap();
    assert!(state.drain.is_none());
    for (scoped, route) in [(false, ADMISSION), (true, RESUME_PRODUCED_DEADLINE)] {
        handoff(p, &mut state, parent, body).unwrap();
        assert!(consume(p, &mut state, child, scoped, route).is_err());
    }
    state.drain = Some(Pending::LocalStart(scope.service()));
    assert!(consume(p, &mut state, child, true, ADMISSION).is_err());
    let (receiver, start, key) = handoff(p, &mut state, parent, body).unwrap();
    assert_eq!(
        (receiver.id, start.id, key),
        (scope.receiver(), scope.child_start(), child)
    );
    assert!(handoff(p, &mut state, parent, body).is_err());
    assert!(consume(p, &mut state, child, true, ADMISSION)
        .unwrap()
        .is_none());
    assert!(consume(p, &mut state, child, true, ADMISSION).is_err());

    // Verify both the identity guard and closed-without-publication guard
    // are emitted, even with the owner's thunk already in the cache.
    let object = compiler.compile().unwrap().0;
    for diagnostic in [
        "wrong deadline report channel",
        "deadline owner did not publish an activation",
    ] {
        assert!(object
            .windows(diagnostic.len())
            .any(|w| w == diagnostic.as_bytes()));
    }
}
