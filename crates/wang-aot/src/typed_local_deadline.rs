//! One linked deadline per activation. PC0 and PC1 share the existing
//! frame but have disjoint control languages. No captured Task selector.
use super::typed_drain::Pending;
use super::*;
use wang_core::ir::{
    AsyncOutput, ContinuationPlan, ResumeEdge, ResumePc, ResumeRegion, ResumeSlot,
    RESUME_PRODUCED_DEADLINE,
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
    if d.worker_key() != worker.key
        || !d.matches(p)
        || !matches!(&worker.params[..],
            [(_, Type::Int(IntTy::I32)), (_, Type::Channel(t)), (_, Type::Arc(v))]
            if **t == i64_ty && **v == i64_ty)
        || plan.slots
            != [
                ResumeSlot::Scalar,
                ResumeSlot::Channel,
                ResumeSlot::RetainedArc,
            ]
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
        || d.signals().len() != 2
        || d.starts().len() != 3
        || d.root_joins().len() != 3
        || d.root_receives().len() != 3
    {
        return Err("invalid local deadline production or resume".into());
    }
    Ok(ADMISSION)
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
    let i = d
        .starts()
        .iter()
        .position(|&start| start == id)
        .ok_or("wrong local deadline site")?;
    if scoped || targets != ADMISSION || key != d.worker_key() || !d.is_direct_start(id) {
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
