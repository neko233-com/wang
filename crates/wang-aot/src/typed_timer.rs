//! Observe an existing root deadline, never create one inside a continuation.
//! A checked handle is borrowed, not a token or a new parent-child edge.
use super::typed_drain::Pending;
use super::*;
use wang_core::ir::{
    AsyncOutput, AsyncTimerObserver, ContinuationPlan, ResumeEdge, ResumePc, ResumeRegion,
    ResumeSlot,
};

const ADMISSION: i64 = typed_unit::SINGLE_TASK_MARKER | 0x10000;

// Called after ordinary expression lowering, so even an already-failed
// deadline is the real Task returned by the one evaluated AfterMs call.
pub(super) fn remember(
    p: &CheckedProject,
    state: &mut FnState,
    producer: u32,
    value: Value,
) -> Result<(), String> {
    let Some(proof) = p.async_timer_observer_producer(producer) else {
        return Ok(());
    };
    if state.drain.is_some() || state.unit_delivery.is_some() || !proof.matches(p) {
        return Err("invalid external timer origin".into());
    }
    state.drain = Some(Pending::Timer(producer, value));
    Ok(())
}

// Only a complete checked root statement starts an observer. In particular,
// an Evaluate is not interchangeable with a binding whose handle is joined.
pub(super) fn authorize_statement(
    p: &CheckedProject,
    state: &mut FnState,
    stmt: &Statement,
) -> Result<(), String> {
    let (site, discarded) = match stmt {
        Statement::Bind { init, .. } => (init.id, false),
        Statement::Evaluate(expr) => (expr.id, true),
        _ => return Ok(()),
    };
    let Some(proof) = p.async_timer_observer_site(site) else {
        return Ok(());
    };
    let Some(Pending::Timer(producer, handle)) = state.drain.take() else {
        return Err("missing external timer binding".into());
    };
    if proof.producer(site) != Some(producer)
        || proof.start_for_producer(producer) != Some(site)
        || proof.discarded(site) != discarded
        || !p.async_start(site).is_some_and(|start| {
            start.target == proof.worker_key() && start.result == AsyncOutput::Unit
        })
    {
        return Err("wrong timer observer statement".into());
    }
    state.drain = Some(Pending::ObserveTimer(site, handle));
    Ok(())
}

pub(super) fn consume_start(
    p: &CheckedProject,
    state: &mut FnState,
    key: &str,
    captures: &[Expr],
    scoped: bool,
    targets: i64,
) -> Result<Option<Value>, String> {
    let Some(proof) = p.async_timer_observer_for(key) else {
        return Ok(None);
    };
    let Some(Pending::ObserveTimer(site, handle)) = state.drain.take() else {
        return Err("missing external timer start".into());
    };
    if scoped
        || targets != ADMISSION
        || !matches!(captures, [arg] if proof.operand(site) == Some(arg.id)
            && matches!(arg.kind, ExprKind::Ident(_)))
    {
        return Err("wrong external timer operand or owner".into());
    }
    Ok(Some(handle))
}

pub(super) fn targets(
    p: &CheckedProject,
    worker: &FnDef,
    plan: &ContinuationPlan,
    proof: &AsyncTimerObserver,
) -> Result<i64, String> {
    let [site] = plan.sites.as_slice() else {
        return Err("expected one timer wait".into());
    };
    let step = plan
        .unit_site(ResumePc::FIRST)
        .ok_or("missing timer step")?;
    if proof.worker_key() != worker.key
        || !proof.matches(p)
        || !matches!(&worker.params[..], [(name, Type::Task)] if name == &step.binding)
        || plan.slots != [ResumeSlot::Task]
        || plan.child_start.is_some()
        || plan.deadline_start.is_some()
        || plan.counted_loop.is_some()
        || !plan.spills.is_empty()
        || site.pc != ResumePc::FIRST
        || site.await_id != step.await_id
        || site.edge != ResumeEdge::Stop
        || site.region != ResumeRegion::ROOT
        || site.task_slot != 0
        || site.alternate_task.is_some()
        || site.incoming_mask != 0
        || site.new_spill_mask != 0
        || site.writeback_mask != 0
        || site.outgoing_mask != 0
        || plan.packed_targets() != 0x10000
        || plan.packed_edges() != 0
    {
        return Err("invalid external timer continuation".into());
    }
    Ok(ADMISSION)
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn external_timer_authority_is_bound_to_the_exact_statement() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    for (source, count) in [
        (
            include_str!("../../wang-core/tests/support/typed_unit_task_after_ms.wang.txt"),
            3,
        ),
        (
            include_str!("../../wang-core/tests/support/typed_unit_task_after_ms_dynamic.wang.txt"),
            1,
        ),
    ] {
        let build = crate::tests::in_memory_build(source);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let p = compiler.program;
        let main = &p.functions[&format!("m{}::main", p.entry)];
        let body = executable_body(p, main).unwrap().unwrap();
        let mut found = 0;
        let mut ctx = Context::new();
        let mut frontend = FunctionBuilderContext::new();
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut frontend);
        let entry = b.create_block();
        b.switch_to_block(entry);
        let handle = b.ins().iconst(types::I64, 1);
        for op in &body.instructions {
            let call = match &op.op {
                Statement::Bind { init, .. } | Statement::Evaluate(init) => init,
                _ => continue,
            };
            let Some(s) = p.async_timer_observer_site(call.id) else {
                continue;
            };
            found += 1;
            let producer = s.producer(call.id).unwrap();
            let key = s.worker_key();
            let worker = &p.functions[key];
            let plan = p.continuation(key).unwrap();
            assert_eq!(
                compiler.checked_unit_targets(worker, plan).unwrap(),
                ADMISSION
            );
            let mut bad = plan.clone();
            bad.sites[0].new_spill_mask = 1;
            assert!(compiler.checked_unit_targets(worker, &bad).is_err());
            assert!(compiler.task_thunk(key).is_err());
            assert_eq!(
                compiler
                    .module
                    .declarations()
                    .get_function_decl(compiler.funcs[key].0)
                    .linkage,
                Linkage::Local
            );
            let args = compiler.call_plan(call).unwrap().arguments();
            let mut state = FnState::new();
            assert!(authorize_statement(p, &mut state, &op.op).is_err());
            let wrong = if s.discarded(call.id) {
                Statement::Bind {
                    name: "fake".to_owned(),
                    init: call.clone(),
                }
            } else {
                Statement::Evaluate(call.clone())
            };
            remember(p, &mut state, producer, handle).unwrap();
            assert!(authorize_statement(p, &mut state, &wrong).is_err());
            remember(p, &mut state, producer, handle).unwrap();
            authorize_statement(p, &mut state, &op.op).unwrap();
            assert!(consume_start(p, &mut state, key, args, true, ADMISSION).is_err());
            remember(p, &mut state, producer, handle).unwrap();
            authorize_statement(p, &mut state, &op.op).unwrap();
            assert_eq!(
                consume_start(p, &mut state, key, args, false, ADMISSION).unwrap(),
                Some(handle)
            );
            assert!(consume_start(p, &mut state, key, args, false, ADMISSION).is_err());
        }
        assert_eq!(found, count);
        b.ins().return_(&[]);
        b.seal_all_blocks();
        b.finalize(compiler.module.target_config());
        // Exercise real binding, status reads, thunk reuse and last discard.
        assert!(!compiler.compile().unwrap().0.is_empty());
    }
}
