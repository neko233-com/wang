//! The fixture is source data only. This group never launches a Wang task.
use std::sync::Arc;
use wang_core::{
    ast::{ExprId, ExprKind},
    checker::Res,
    driver::build_sources,
    ir::{
        executable_body, AsyncOutput, Inputs, PayloadLane, ResumeEdge, ResumePc, ResumeSlot,
        Statement, TaskOutcomeCase, TYPED_ASYNC_ENABLED,
    },
    CheckedProject, Diagnostic, Type,
};

const RACE: &str = include_str!("support/typed_unit_race.wang.txt");
const OBSERVE: &str = r#"
fn finished() {}
async fn observe(target:Task, out:Channel<int32>) {
    let result = await target;
    let code:int32 = match (result) {
        TaskOutcome.Ready() => 1,
        TaskOutcome.Cancelled() => 2,
        TaskOutcome.Failed() => 3
    };
    out.TrySend(code);
}
fn main() {
    let target = Task.Launch(finished);
    let out:Channel<int32> = Channel.Create(1);
    let job = observe(target, out);
    job.Join();
}
"#;

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn captured_unit_proof_is_a_single_direct_wait_not_a_produced_child_or_deadline() {
    for (source, name, owner) in [(RACE, "waiter", true), (OBSERVE, "observe", false)] {
        let checked = check(source);
        if !TYPED_ASYNC_ENABLED {
            assert!(
                checked.is_err(),
                "default must not run a Unit observer inline"
            );
            continue;
        }
        let p = checked.unwrap();
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let starts = (0..p.resolutions.len() as ExprId)
            .filter_map(|id| p.async_start(id))
            .collect::<Vec<_>>();
        assert_eq!(starts.len(), 1);
        assert_eq!(starts[0].target, key);
        assert_eq!(starts[0].result, AsyncOutput::Unit);
        assert!(!p.is_async_producer(&key));
        let plan = p.continuation(&key).unwrap();
        let unit = plan.unit_await.as_ref().unwrap();
        assert!(unit.matches(&p, worker, plan));
        assert_eq!(unit.binding, "target");
        let mut expected = vec![ResumeSlot::Task, ResumeSlot::Channel];
        if owner {
            expected.push(ResumeSlot::RetainedArc);
        }
        assert_eq!(plan.slots, expected);
        assert_eq!(plan.packed_targets(), 1 << 16);
        assert_eq!(plan.packed_edges(), 0);
        assert!(plan.child_start.is_none() && plan.deadline_start.is_none());
        let site = plan.site(ResumePc::FIRST).unwrap();
        assert_eq!(site.edge, ResumeEdge::Stop);
        assert_eq!(site.await_id, unit.await_id);
        let body = executable_body(&p, worker).unwrap().unwrap();
        let Statement::Bind { init, .. } = &site.instructions(body).unwrap()[0].op else {
            panic!()
        };
        let Res::Compute { op } = p.resolutions[init.id as usize] else {
            panic!()
        };
        assert_eq!(op.opcode(), "await.unit");
        assert!(matches!(op.bind(init).unwrap(), Inputs::AwaitUnit(e)
            if e.id == unit.operand && matches!(&e.kind,ExprKind::Ident(n) if n=="target")));
        for case in [
            TaskOutcomeCase::Ready,
            TaskOutcomeCase::Cancelled,
            TaskOutcomeCase::Failed,
        ] {
            let expected = case.unit_descriptor(p.entry);
            assert_ne!(expected.enum_key(), case.descriptor(p.entry).enum_key());
            assert_eq!(expected.lane(), PayloadLane::Unit);
            assert_eq!(
                p.types[init.id as usize],
                Type::PayloadEnum(expected.enum_key().into())
            );
            assert_eq!(
                p.resolutions
                    .iter()
                    .filter(|r| matches!(r,Res::PayloadPattern{case,..} if case == &expected))
                    .count(),
                1
            );
        }
        let mut wrong = unit.clone();
        wrong.operand = wrong.await_id;
        assert!(!wrong.matches(&p, worker, plan));
        let mut wrong = plan.clone();
        wrong.sites[0].task_slot = 1;
        assert!(!unit.matches(&p, worker, &wrong));
        assert!(!unit.matches(&p, &p.functions[&format!("m{}::main", p.entry)], plan));
    }
}

#[test]
fn unit_rejects_forged_results_and_unproved_capture_or_exit_paths() {
    for (source, old, new, code) in [
        (OBSERVE,"TaskOutcome.Ready()","TaskOutcome.Ready(v)",Some("E_PAYLOAD_ENUM_PATTERN")),
        (OBSERVE,"TaskOutcome.Cancelled()","TaskOutcome.Pending()",Some("E_PAYLOAD_ENUM_PATTERN")),
        (OBSERVE,"TaskOutcome.Failed() => 3","_ => 3",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,",\n        TaskOutcome.Failed() => 3","",Some("E_MATCH_MISSING")),
        (OBSERVE,"await target;","await target.Join();",None),
        (OBSERVE,"let result = await target;","let alias = target; let result = await alias;",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,"let result = await target;","let target = target; let result = await target;",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,"let code:","let again = await target; let code:",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,"observe(target, out);","observe(Task.Launch(finished), out);",Some("E_ASYNC_UNPROVEN")),
        (OBSERVE,"observe(target, out);","observe(Task.AfterMs(1), out);",None),
        (OBSERVE,"let job = observe(target, out);","let job = Task.LaunchResumable(observe, target, out);",Some("E_TASK_RESUME_UNPROVEN")),
        (OBSERVE,"let job = observe(target, out);","let job = observe(target, out); let other = Task.LaunchResumable(observe, target, out);",Some("E_TASK_RESUME_UNPROVEN")),
        (OBSERVE,"out.TrySend(code);","out.Send(code);",Some("E_ASYNC_UNPROVEN")),
        (RACE,"out.TrySend(shared.Get());","out.TrySend(1);",Some("E_ASYNC_UNPROVEN")),
        (RACE,"waiter(target, out, shared);","waiter(target, out, shared.Clone());",Some("E_ASYNC_UNPROVEN")),
    ] {
        let src = source.replace(old,new);
        assert_ne!(src,source);
        let errors = check(&src).unwrap_err();
        if let (true, Some(code)) = (TYPED_ASYNC_ENABLED, code) {
            assert!(errors.iter().any(|d| d.code.as_deref()==Some(code) && d.span.is_some()),"{new}: {errors:?}");
        }
    }
}

#[test]
fn retained_join_still_uses_the_status_projection() {
    let source = RACE
        .replace(
            &RACE[RACE.find("let result =").unwrap()..RACE.find("if completed").unwrap()],
            "let completed = await target.Join();\n    ",
        )
        .replace(
            "waiter(target, out, shared);",
            "Task.LaunchResumable(waiter, target, out, shared);",
        );
    let p = check(&source).unwrap();
    let plan = p.continuation(&format!("m{}::waiter", p.entry)).unwrap();
    assert!(plan.unit_await.is_none() && plan.child_start.is_none());
    let Res::Compute { op } = p.resolutions[plan.sites[0].await_id as usize] else {
        panic!()
    };
    assert_eq!(op.opcode(), "await.task.join.sync");
}
