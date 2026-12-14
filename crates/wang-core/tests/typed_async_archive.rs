//! Source archives must be rechecked, never reinterpreted under another async mode.
use std::path::PathBuf;

use wang_core::checker::{CheckedProject, Res};
use wang_core::driver::{build_sources, Build};
use wang_core::ir::{AsyncOutput, TaskOutcomeCase, TYPED_ASYNC_ENABLED};
use wang_core::wanglib::{
    encode_for, open_bytes, open_bytes_for_consumer, ArchiveConsumer, ArchiveTarget, LibHeader,
    ABI_VERSION,
};

const SOURCE: &str = include_str!("support/typed_async_archive.wang");
const MAGIC: &[u8] = b"WANGLIB\x01";

fn build(source: &str) -> Build {
    let checked = build_sources("entry.wang", &[("entry.wang".into(), source.into())]).unwrap();
    Build::from_checked(checked, PathBuf::from("."), "probe", "1.0.0")
}

fn image(header: &impl serde::Serialize) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    serde_json::to_writer(&mut bytes, header).unwrap();
    bytes
}

#[test]
fn writer_and_reader_agree_even_for_source_without_async() {
    let bytes = encode_for(&build("fn main() {}"), "server").unwrap();
    let header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.format, "wanglib/1");
    assert_eq!(header.abi, if TYPED_ASYNC_ENABLED { 3 } else { 2 });
    assert_eq!(header.abi, ABI_VERSION);
    assert_eq!(open_bytes(&bytes).unwrap().name, "probe");
}

#[test]
fn incompatible_or_missing_abi_fails_before_wang_source_and_installation() {
    // No optional extension: even old binaries must be able to reject the typed ABI.
    let mut header = serde_json::json!({
        "format": "wanglib/1", "name": "probe", "version": "1",
        "entry": "entry.wang", "files": [{"name": "entry.wang", "source": "fn main("}]
    });
    let error = open_bytes(&image(&header)).err().unwrap();
    assert!(
        error.contains("missing field") && error.contains("abi"),
        "{error}"
    );

    let incompatible = if TYPED_ASYNC_ENABLED { 2 } else { 3 };
    for abi in [incompatible, u32::MAX] {
        header["abi"] = abi.into();
        let bytes = image(&header);
        for consumer in [
            ArchiveConsumer::Interpreter,
            ArchiveConsumer::NativePlugin,
            ArchiveConsumer::Exact(ArchiveTarget::Server),
        ] {
            let error = open_bytes_for_consumer(&bytes, consumer).err().unwrap();
            assert!(
                error.starts_with(&format!(".wanglib ABI {abi} is not supported")),
                "{error}"
            );
            assert!(
                error.contains(&format!("expected ABI {ABI_VERSION}")),
                "{error}"
            );
            assert!(!error.contains("entry.wang"), "{error}");
        }
    }
}

fn assert_nominal(project: &CheckedProject, producer: &str, payload: &str) {
    let owner = project.entry;
    let plan = project.continuation(&format!("m{owner}::consume")).unwrap();
    let child = plan.child_start.as_ref().unwrap();
    let start = project.async_start(child.producer).unwrap();
    assert_eq!(start.target, format!("m{owner}::{producer}"));
    assert_eq!(start.target, child.target);
    assert_eq!(start.result, AsyncOutput::Int32);
    assert_eq!(plan.sites.len(), 1);
    assert_eq!(plan.sites[0].await_id, child.await_id);

    let mut patterns: Vec<_> = project
        .resolutions
        .iter()
        .filter_map(|res| match res {
            Res::PayloadPattern { case, binding } => Some((
                case.clone(),
                binding.as_ref().map(|(name, _)| name.as_str()),
            )),
            _ => None,
        })
        .collect();
    patterns.sort_by_key(|(case, _)| case.ordinal());
    assert_eq!(
        patterns,
        [
            (TaskOutcomeCase::Ready.descriptor(owner), Some(payload)),
            (TaskOutcomeCase::Cancelled.descriptor(owner), None),
            (TaskOutcomeCase::Failed.descriptor(owner), None),
        ]
    );
}

#[test]
fn nominal_child_is_rechecked_only_by_the_compatible_reader() {
    if !TYPED_ASYNC_ENABLED {
        let typed = image(&serde_json::json!({
            "format": "wanglib/1", "abi": 3, "name": "probe", "version": "1",
            "entry": "entry.wang", "files": [{"name": "entry.wang", "source": SOURCE}]
        }));
        let error = open_bytes(&typed).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    let bytes = {
        let original = build(SOURCE);
        assert_nominal(&original.program, "score", "value");
        encode_for(&original, "server").unwrap()
    };
    let cold = open_bytes(&bytes).unwrap();
    assert_nominal(&cold.program, "score", "value");

    // Same package, different source. Rebind both the launch and Ready payload.
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.files.len(), 1);
    header.files[0].source = SOURCE.replace("score", "other").replace("value", "item");
    let changed = open_bytes(&image(&header)).unwrap();
    assert_nominal(&changed.program, "other", "item");

    for (before, after, diagnostic) in [
        ("TaskOutcome.Cancelled() => -1,", "", "E_MATCH_MISSING"),
        (
            "TaskOutcome.Failed()",
            "TaskOutcome.Failed(x)",
            "E_PAYLOAD_ENUM_PATTERN",
        ),
    ] {
        header.files[0].source = SOURCE.replace(before, after);
        let error = open_bytes(&image(&header)).err().unwrap();
        assert!(error.contains(diagnostic), "{error}");
    }
    assert_nominal(&cold.program, "score", "value");
}

// Check against the body and operand IDs of *this* load, not those of a
// previous build with the same package name, entry and version.
fn assert_unit_capture(project: &CheckedProject, binding: &str) {
    use wang_core::ast::ExprKind;
    use wang_core::ir::{executable_body, Inputs, ResumeEdge, ResumePc, ResumeSlot, Statement};
    use wang_core::Type;

    let key = format!("m{}::waiter", project.entry);
    let worker = &project.functions[&key];
    let plan = project.continuation(&key).unwrap();
    let unit = plan.unit_await.as_ref().expect("captured Unit wait");
    assert!(unit.matches(project, worker, plan));
    assert_eq!(
        plan.slots,
        [
            ResumeSlot::Task,
            ResumeSlot::Channel,
            ResumeSlot::RetainedArc
        ]
    );
    assert_eq!(plan.packed_targets(), 1 << 16);
    assert!(plan.child_start.is_none() && plan.deadline_start.is_none() && plan.spills.is_empty());
    let [site] = plan.sites.as_slice() else {
        panic!("expected a single wait")
    };
    assert_eq!(site.pc, ResumePc::FIRST);
    assert_eq!(site.edge, ResumeEdge::Stop);
    assert_eq!(site.task_slot, 0);
    assert_eq!(worker.params[site.task_slot].0, binding);
    assert_eq!(unit.binding, binding);

    let body = executable_body(project, worker).unwrap().unwrap();
    let Statement::Bind { init, .. } = &site.instructions(body).unwrap()[0].op else {
        panic!("missing wait binding")
    };
    assert_eq!(site.await_id, init.id);
    assert_eq!(unit.await_id, init.id);
    let Res::Compute { op } = project.resolutions[init.id as usize] else {
        panic!("missing checked await")
    };
    let Inputs::AwaitUnit(task) = op.bind(init).unwrap() else {
        panic!("expected a Unit wait, not a Join status or signed child")
    };
    assert_eq!(task.id, unit.operand);
    assert_eq!(project.types[task.id as usize], Type::Task);
    assert!(matches!(&task.kind, ExprKind::Ident(name) if name == binding));
    let cases: Vec<_> = project
        .resolutions
        .iter()
        .filter_map(|res| match res {
            Res::PayloadPattern {
                case,
                binding: None,
            } => Some(case.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        cases,
        [
            TaskOutcomeCase::Ready,
            TaskOutcomeCase::Cancelled,
            TaskOutcomeCase::Failed
        ]
        .map(|case| case.unit_descriptor(project.entry))
    );
}

#[test]
fn cold_unit_race_rechecks_the_captured_task_and_nominal_outcome() {
    const RACE: &str = include_str!("support/typed_unit_race.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format": "wanglib/1", "abi": 3, "name": "probe", "version": "1",
            "entry": "entry.wang", "files": [{"name": "entry.wang", "source": RACE}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    let bytes = encode_for(&build(RACE), "server").unwrap();
    let original = open_bytes(&bytes).unwrap();
    assert_unit_capture(&original.program, "target");
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.abi, 3);
    assert_eq!(header.files.len(), 1);
    // Shift the expression stream and rename only the waiter's formal and use.
    // Its caller still passes the original local 'target' in capture slot zero.
    header.files[0].source = format!("fn extra() -> int {{ return 5; }}\n{RACE}")
        .replace("waiter(target: Task", "waiter(captured: Task")
        .replace("await target;", "await captured;");
    let shifted = open_bytes(&image(&header)).unwrap();
    assert_unit_capture(&shifted.program, "captured");

    // Same ABI, but a payload binding is not legal for a Unit Ready case.
    header.files[0].source = RACE.replace("TaskOutcome.Ready()", "TaskOutcome.Ready(value)");
    let error = open_bytes(&image(&header)).err().unwrap();
    assert!(error.contains("E_PAYLOAD_ENUM_PATTERN"), "{error}");
    assert_unit_capture(&original.program, "target");
}

#[test]
fn cold_two_unit_waits_rebind_both_operands_and_only_spill_ordinary_values() {
    use wang_core::ast::ExprKind;
    use wang_core::ir::{executable_body, Inputs, ResumeEdge, ResumeSlot, Statement};
    use wang_core::types::{IntTy, Type};

    const PAIR: &str = include_str!("support/typed_unit_two_joins.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format": "wanglib/1", "abi": 3, "name": "probe", "version": "1",
            "entry": "entry.wang", "files": [{"name": "entry.wang", "source": PAIR}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    let check = |project: &CheckedProject, second_name: &str| {
        let key = format!("m{}::work", project.entry);
        let worker = &project.functions[&key];
        let body = executable_body(project, worker).unwrap().unwrap();
        let plan = project.continuation(&key).unwrap();
        assert!(plan
            .unit_await
            .as_ref()
            .unwrap()
            .matches(project, worker, plan));
        assert_eq!(
            plan.slots,
            [
                ResumeSlot::Task,
                ResumeSlot::Task,
                ResumeSlot::Channel,
                ResumeSlot::RetainedArc
            ]
        );
        let [first, second] = plan.sites.as_slice() else {
            panic!("expected two waits")
        };
        assert_eq!(first.edge, ResumeEdge::Jump(second.pc));
        assert_eq!(second.edge, ResumeEdge::Stop);
        assert_eq!((plan.packed_targets(), plan.packed_edges()), (0x30004, 2));
        assert_ne!(first.await_id, second.await_id);
        for (slot, site, name) in [(0, first, "first"), (1, second, second_name)] {
            assert_eq!(site.pc.number(), slot + 1);
            assert_eq!(site.task_slot, slot);
            let unit = plan.unit_site(site.pc).unwrap();
            let Statement::Bind { init, .. } = &site.instructions(body).unwrap()[0].op else {
                panic!("missing wait binding")
            };
            assert_eq!(unit.await_id, init.id);
            assert_eq!(site.await_id, init.id);
            assert_eq!(unit.binding, name);
            assert_eq!(worker.params[slot].0, name);
            let Res::Compute { op } = project.resolutions[init.id as usize] else {
                panic!("missing checked await")
            };
            let Inputs::AwaitUnit(task) = op.bind(init).unwrap() else {
                panic!("expected a captured Unit wait")
            };
            assert_eq!(unit.operand, task.id);
            assert!(matches!(&task.kind, ExprKind::Ident(id) if id == name));
        }
        // The projected bool, owned clone and scalar survive; neither nominal outcome does.
        assert_eq!((first.incoming_mask, first.outgoing_mask), (0, 7));
        assert_eq!((second.incoming_mask, second.new_spill_mask), (7, 0));
        let spills: Vec<_> = plan
            .spills
            .iter()
            .map(|s| (s.binding.as_str(), &s.ty))
            .collect();
        assert_eq!(
            spills,
            [
                ("first_ok", &Type::Bool),
                ("retained", &worker.params[3].1),
                ("saved", &Type::Int(IntTy::I64)),
            ]
        );
    };

    let bytes = encode_for(&build(PAIR), "server").unwrap();
    let original = open_bytes(&bytes).unwrap();
    check(&original.program, "second");
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.files.len(), 1);
    // Perturb both expression positions, then change only the second formal.
    header.files[0].source = format!("fn extra() -> int {{ return 5; }}\n{PAIR}")
        .replacen("second: Task", "other: Task", 1)
        .replacen("await second;", "await other;", 1);
    check(&open_bytes(&image(&header)).unwrap().program, "other");

    // The same runtime handle may occupy both slots, but the source must select
    // its own promised slot at PC2. An old checked plan cannot authorize this edit.
    header.files[0].source = PAIR.replacen("await second;", "await first;", 1);
    let error = open_bytes(&image(&header)).err().unwrap();
    assert!(error.contains("E_ASYNC_UNPROVEN"), "{error}");
    check(&original.program, "second");
}

#[test]
fn cold_unit_chain_reproves_the_third_slot_and_the_repeated_capture() {
    use std::collections::HashSet;
    use wang_core::ast::ExprKind;
    use wang_core::ir::{executable_body, Inputs, ResumeEdge, Statement};
    use wang_core::types::{IntTy, Type};

    const CHAIN: &str = include_str!("support/typed_unit_chain.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format": "wanglib/1", "abi": 3, "name": "probe", "version": "1",
            "entry": "entry.wang", "files": [{"name": "entry.wang", "source": CHAIN}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    fn check(project: &CheckedProject, last: &str) {
        // A synchronous helper call in main is not itself a worker launch.
        assert!(project.is_async_driver(&format!("m{}::drive", project.entry)));
        let (mut drivers, mut starts) = (0, 0);
        for (index, resolution) in project.resolutions.iter().enumerate() {
            let Res::Fn { module, name, .. } = resolution else {
                continue;
            };
            let id = index as wang_core::ast::ExprId;
            if name == "drive" {
                assert!(project.is_async_driver_call(id, *module, name));
                assert!(project.async_start(id).is_none());
                drivers += 1;
            } else if name == "chain" {
                assert!(!project.is_async_driver_call(id, *module, "drive"));
                assert_eq!(project.async_start(id).unwrap().result, AsyncOutput::Unit);
                starts += 1;
            }
        }
        assert_eq!((drivers, starts), (2, 1));
        for (function, slots, targets, live) in [
            ("chain", [0, 1, 2], 0x70024, 15),
            ("spill_failure", [0, 1, 0], 0x30004, 31),
        ] {
            let key = format!("m{}::{function}", project.entry);
            let worker = &project.functions[&key];
            let body = executable_body(project, worker).unwrap().unwrap();
            let plan = project.continuation(&key).unwrap();
            assert!(plan
                .unit_await
                .as_ref()
                .unwrap()
                .matches(project, worker, plan));
            let [one, two, three] = plan.sites.as_slice() else {
                panic!("expected three waits")
            };
            assert_eq!(one.edge, ResumeEdge::Jump(two.pc));
            assert_eq!(two.edge, ResumeEdge::Jump(three.pc));
            assert_eq!(three.edge, ResumeEdge::Stop);
            assert_eq!(
                (plan.packed_targets(), plan.packed_edges()),
                (targets, 0x402)
            );
            let mut ids = HashSet::new();
            let mut incoming = 0;
            for (index, site) in plan.sites.iter().enumerate() {
                let slot = slots[index];
                let outgoing = [3, live, live][index];
                assert_eq!(site.pc.number(), index + 1);
                assert_eq!(site.task_slot, slot);
                assert_eq!(
                    (site.incoming_mask, site.new_spill_mask, site.outgoing_mask),
                    (incoming, outgoing ^ incoming, outgoing)
                );
                incoming = outgoing;
                let unit = plan.unit_site(site.pc).unwrap();
                let Statement::Bind { init, .. } = &site.instructions(body).unwrap()[0].op else {
                    panic!("missing wait binding")
                };
                let Res::Compute { op } = project.resolutions[init.id as usize] else {
                    panic!("missing checked await")
                };
                let Inputs::AwaitUnit(task) = op.bind(init).unwrap() else {
                    panic!("not a captured Unit wait")
                };
                // PC3 may use PC1's capture, but never its expression or proof.
                assert!(ids.insert(init.id) && ids.insert(task.id));
                assert_eq!(
                    (site.await_id, unit.await_id, unit.operand),
                    (init.id, init.id, task.id)
                );
                assert_eq!(unit.binding, worker.params[slot].0);
                assert!(matches!(&task.kind, ExprKind::Ident(name) if name == &unit.binding));
            }

            let scalar = Type::Int(IntTy::I64);
            let spills: Vec<_> = plan
                .spills
                .iter()
                .map(|s| (s.binding.as_str(), &s.ty))
                .collect();
            if function == "chain" {
                assert_eq!(worker.params[2].0, last);
                assert_eq!(
                    spills,
                    [
                        ("a", &Type::Bool),
                        ("x", &scalar),
                        ("b", &Type::Bool),
                        ("y", &scalar)
                    ]
                );
            } else {
                let owner = &worker.params[2].1;
                assert_eq!(
                    spills,
                    [
                        ("a", &Type::Bool),
                        ("held1", owner),
                        ("b", &Type::Bool),
                        ("held2", owner),
                        ("saved", &scalar)
                    ]
                );
            }
        }
    }

    let bytes = encode_for(&build(CHAIN), "server").unwrap();
    let original = open_bytes(&bytes).unwrap();
    check(&original.program, "third");
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.files.len(), 1);
    header.files[0].source = format!("fn extra() -> int {{ return 5; }}\n{CHAIN}")
        .replacen("third: Task", "last_task: Task", 1)
        .replacen("await third;", "await last_task;", 1);
    check(&open_bytes(&image(&header)).unwrap().program, "last_task");

    header.files[0].source = CHAIN.replacen("await third;", "await second;", 1);
    let error = open_bytes(&image(&header)).err().unwrap();
    assert!(error.contains("E_ASYNC_UNPROVEN"), "{error}");
    check(&original.program, "third");
}

#[test]
fn cold_unit_sequence_reproves_eight_waits_and_twelve_scalar_spills() {
    use std::collections::HashSet;
    use wang_core::ast::ExprKind;
    use wang_core::ir::{executable_body, Inputs, MatchPlan, ResumeEdge, ResumeSlot, Statement};
    use wang_core::types::{IntTy, Type};

    const SEQUENCE: &str = include_str!("support/typed_unit_sequence_limit.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format": "wanglib/1", "abi": 3, "name": "probe", "version": "1",
            "entry": "entry.wang", "files": [{"name": "entry.wang", "source": SEQUENCE}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        assert!(error.contains("expected ABI 2"), "{error}");
        return;
    }

    let check = |project: &CheckedProject, capture: &str| {
        let key = format!("m{}::maximum", project.entry);
        // Even a discarded root-scope handle must have checked launch authority.
        let main = &project.functions[&project.main_key().unwrap()];
        let root = executable_body(project, main).unwrap().unwrap();
        let Statement::Evaluate(call) = &root.instructions.last().unwrap().op else {
            panic!("expected the discarded root call")
        };
        let start = project.async_start(call.id).unwrap();
        assert_eq!(start.target, key);
        assert_eq!(start.result, AsyncOutput::Unit);

        let worker = &project.functions[&key];
        let body = executable_body(project, worker).unwrap().unwrap();
        let plan = project.continuation(&key).unwrap();
        assert!(plan
            .unit_await
            .as_ref()
            .unwrap()
            .matches(project, worker, plan));
        assert_eq!(plan.slots, [ResumeSlot::Task]);
        assert_eq!(worker.params[0].0, capture);
        assert_eq!(plan.packed_targets(), 0x10000);
        assert_eq!(plan.packed_edges(), 0x0080_4020_1008_0402);
        let masks = [7, 31, 127, 511, 1023, 2047, 4095, 4095];
        assert_eq!(plan.sites.len(), masks.len());

        let mut ids = HashSet::new();
        let mut incoming = 0;
        for (index, site) in plan.sites.iter().enumerate() {
            assert_eq!((site.pc.number(), site.task_slot), (index + 1, 0));
            assert_eq!(
                site.edge,
                plan.sites
                    .get(index + 1)
                    .map_or(ResumeEdge::Stop, |next| ResumeEdge::Jump(next.pc))
            );
            let outgoing = masks[index];
            assert_eq!(
                (
                    site.incoming_mask,
                    site.new_spill_mask,
                    site.outgoing_mask,
                    site.writeback_mask
                ),
                (incoming, incoming ^ outgoing, outgoing, 0)
            );
            incoming = outgoing;

            // One handle recurs, not the wait, operand, match or subject expression.
            let unit = plan.unit_site(site.pc).unwrap();
            let step = site.instructions(body).unwrap();
            let (Statement::Bind { name, init }, Statement::Bind { init: matched, .. }) =
                (&step[0].op, &step[1].op)
            else {
                panic!("missing wait or projection")
            };
            let Res::Compute { op } = project.resolutions[init.id as usize] else {
                panic!("missing checked await")
            };
            let Inputs::AwaitUnit(task) = op.bind(init).unwrap() else {
                panic!("expected a captured Unit wait")
            };
            assert_eq!(unit.binding, capture);
            assert_eq!(
                (site.await_id, unit.await_id, unit.operand),
                (init.id, init.id, task.id)
            );
            assert!(matches!(&task.kind, ExprKind::Ident(id) if id == capture));
            let projection = MatchPlan::checked(matched, &project.resolutions).unwrap();
            assert!(matches!(&projection.subject.kind, ExprKind::Ident(id) if id == name));
            for id in [init.id, task.id, matched.id, projection.subject.id] {
                assert!(
                    ids.insert(id),
                    "repeated expression {id} at PC {}",
                    index + 1
                );
            }
        }

        // The last projection and every nominal outcome are local to their step.
        let names = [
            "a0", "s0", "s1", "a1", "s2", "a2", "s3", "a3", "s4", "a4", "a5", "a6",
        ];
        assert_eq!(plan.spills.len(), names.len());
        for (spill, name) in plan.spills.iter().zip(names) {
            assert_eq!(spill.binding, name);
            assert_eq!(
                spill.ty,
                if name.starts_with('a') {
                    Type::Bool
                } else {
                    Type::Int(IntTy::I32)
                }
            );
        }
    };

    let bytes = encode_for(&build(SEQUENCE), "server").unwrap();
    let original = open_bytes(&bytes).unwrap();
    check(&original.program, "target");
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.abi, 3);
    assert_eq!(header.files.len(), 1);
    header.files[0].source = format!("fn extra() -> int {{ return 5; }}\n{SEQUENCE}")
        .replace("target: Task", "observed: Task")
        .replace("await target;", "await observed;");
    check(&open_bytes(&image(&header)).unwrap().program, "observed");

    // Keep the ninth-site probe at twelve spills: a7 now crosses a wait,
    // so inline one integer. Test the thirteenth spill independently at PC8.
    let last = &SEQUENCE[SEQUENCE.find("let outcome_a7").unwrap()..SEQUENCE.find("if a0").unwrap()];
    let ninth = SEQUENCE
        .replace("let s4 = 13;", "")
        .replace(" + s4", " + 13")
        .replace("if a0", &format!("{}if a0", last.replace("a7", "a8")));
    assert_eq!(ninth.matches("await target;").count(), 9);
    assert!(!ninth.contains("s4"));
    for (probe, changed) in [
        (
            "extra capture",
            SEQUENCE
                .replace("target: Task", "target: Task, other: Task")
                .replace("maximum(upstream);", "maximum(upstream, upstream);"),
        ),
        ("ninth wait", ninth),
        (
            "thirteenth spill",
            SEQUENCE.replace("let outcome_a7", "let extra = 9; let outcome_a7"),
        ),
    ] {
        assert_ne!(changed, SEQUENCE);
        header.files[0].source = changed;
        let error = open_bytes(&image(&header)).err().expect(probe);
        assert!(error.contains("E_ASYNC_UNPROVEN"), "{probe}: {error}");
    }
    check(&original.program, "target");
}

#[test]
fn cold_scoped_handoff_rebinds_the_launch_send_and_receive_as_one_proof() {
    use wang_core::ast::{Expr, ExprKind, Stmt};
    use wang_core::ir::{Call, CallTarget};
    use wang_core::Type;

    const RACE: &str = include_str!("support/typed_unit_scope_race.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format": "wanglib/1", "abi": 3, "name": "probe", "version": "1",
            "entry": "entry.wang", "files": [{"name": "entry.wang", "source": RACE}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    fn binding<'a>(stmts: &'a [Stmt], expected: &str) -> (usize, &'a Expr) {
        stmts
            .iter()
            .enumerate()
            .find_map(|(index, stmt)| match stmt {
                Stmt::Let {
                    name,
                    mutable: false,
                    init,
                    ..
                } if name == expected => Some((index, init)),
                _ => None,
            })
            .unwrap()
    }

    fn call<'a>(p: &'a CheckedProject, expr: &'a Expr) -> Call<'a> {
        Call::lower(expr, &p.resolutions[expr.id as usize]).unwrap()
    }

    let check = |p: &CheckedProject, parent: &str, child: &str, slots: [usize; 3]| {
        let parent_key = format!("m{}::{parent}", p.entry);
        let child_key = format!("m{}::{child}", p.entry);
        let proof = p.async_scope_parent(&parent_key).unwrap();
        assert!(proof.matches(p));
        assert_eq!(proof.parent_key(), parent_key);
        assert_eq!(proof.child_key(), child_key);
        assert_eq!(proof.parent_slots(), slots);

        // Resolve independently from the new source, never from a saved certificate.
        let main = &p.functions[&p.main_key().unwrap()];
        let Stmt::For { body, .. } = &main.body.as_ref().unwrap().stmts[0] else {
            panic!("missing handoff loop")
        };
        let (created, create) = binding(&body.stmts, "children");
        let (launched, launch) = binding(&body.stmts, "scope");
        let (received, receive) = binding(&body.stmts, "child");
        assert!(created < launched && received == launched + 1);
        let channel = call(p, create);
        assert!(matches!(
            channel.target,
            CallTarget::Builtin("Channel.Create")
        ));
        assert!(matches!(
            channel.arguments(),
            [Expr {
                kind: ExprKind::Int(1),
                ..
            }]
        ));
        let scoped = call(p, launch);
        assert!(matches!(
            scoped.target,
            CallTarget::Builtin("Task.LaunchScoped")
        ));
        let [worker, args @ ..] = scoped.arguments() else {
            panic!("missing parent")
        };
        assert!(
            matches!(&p.resolutions[worker.id as usize], Res::FnRef {module,name}
            if *module == p.entry && name == parent)
        );
        assert_eq!(args.len(), 3);
        for (slot, role) in slots.into_iter().zip(["target", "children", "effects"]) {
            assert!(matches!(&args[slot].kind, ExprKind::Ident(n) if n == role));
        }
        let task_channel = Type::Channel(Box::new(Type::Task));
        assert_eq!(p.types[args[slots[1]].id as usize], task_channel);
        let CallTarget::BuiltinMethod {
            name: "Receive",
            receiver,
        } = call(p, receive).target
        else {
            panic!("missing child receipt")
        };
        assert!(matches!(&receiver.kind, ExprKind::Ident(n) if n == "children"));
        assert_eq!(p.types[receive.id as usize], Type::Task);
        assert!(proof.matches_handoff(create.id, launch.id, receive.id));
        assert!(proof.matches_launch(launch.id, worker.id));
        assert_eq!(
            p.async_scope_for_launch(launch.id).unwrap().parent_key(),
            parent_key
        );
        assert!(p.async_start(launch.id).is_none());

        let callback = &p.functions[&parent_key];
        let [Stmt::Expr(send)] = callback.body.as_ref().unwrap().stmts.as_slice() else {
            panic!("expected one direct send")
        };
        let transfer = call(p, send);
        let CallTarget::BuiltinMethod {
            name: "Send",
            receiver: sender,
        } = transfer.target
        else {
            panic!("missing observer transfer")
        };
        let [start] = transfer.arguments() else {
            panic!("expected one queued start")
        };
        assert_eq!(p.types[sender.id as usize], task_channel);
        assert!(matches!(&sender.kind, ExprKind::Ident(n) if n == &callback.params[slots[1]].0));
        assert!(proof.matches_send(send.id, sender.id, start.id));
        assert_eq!(
            p.async_scope_for_start(start.id).unwrap().parent_key(),
            parent_key
        );
        let child_start = p.async_start(start.id).unwrap();
        assert_eq!(child_start.target, child_key);
        assert_eq!(child_start.result, AsyncOutput::Unit);
        let plan = p.continuation(&child_key).unwrap();
        assert!(plan
            .unit_await
            .as_ref()
            .unwrap()
            .matches(p, &p.functions[&child_key], plan));
        assert!(!proof.matches_send(send.id, receiver.id, start.id));
        assert!(!proof.matches_launch(launch.id, start.id));
        assert!(!proof.matches_handoff(create.id, launch.id, send.id));
        [
            create.id, launch.id, worker.id, receive.id, send.id, sender.id, start.id,
        ]
    };

    let bytes = encode_for(&build(RACE), "server").unwrap();
    let cold = open_bytes(&bytes).unwrap();
    let ids = check(&cold.program, "parent", "continuation", [0, 1, 2]);
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.abi, 3);
    assert_eq!(header.files.len(), 1);
    header.files[0].source = format!("fn extra() -> int {{ return 5; }}\n{RACE}")
        .replace(
            "parent(target: Task, children: Channel<Task>, effects: Channel<int>)",
            "relay(children: Channel<Task>, effects: Channel<int>, target: Task)",
        )
        .replace(
            "parent, target, children, effects",
            "relay, children, effects, target",
        )
        .replace("continuation", "observe");
    let shifted = open_bytes(&image(&header)).unwrap();
    let rebound = check(&shifted.program, "relay", "observe", [2, 0, 1]);
    assert!(ids.into_iter().zip(rebound).all(|(old, new)| old != new));

    for (before, after) in [
        ("Task.LaunchScoped(parent,", "Task.Launch(parent,"),
        ("Channel<Task> = Channel.Create(1)", "Channel<Task> = Channel.Create(2)"),
        ("let scope =", "var scope ="),
        ("children.Send(", "let alias = children; alias.Send("),
        ("let child = children.Receive();",
         "let other: Channel<Task> = Channel.Create(1); let child = other.Receive();"),
        ("fn main() {",
         "fn stray(t: Task, c: Channel<Task>, e: Channel<int>) { Task.Launch(parent, t, c, e); }\nfn main() {"),
    ] {
        header.files[0].source = RACE.replace(before, after);
        assert_ne!(header.files[0].source, RACE);
        let error = open_bytes(&image(&header)).err().expect(after);
        assert!(error.contains("E_ASYNC_UNPROVEN"), "{after}: {error}");
    }
    assert_eq!(
        check(&cold.program, "parent", "continuation", [0, 1, 2]),
        ids
    );
}

#[test]
fn cold_scope_reproves_a_bound_observer_and_both_parent_launch_modes() {
    use wang_core::ast::{ExprId, ExprKind, Stmt};
    use wang_core::ir::{executable_body, Call, CallTarget, ResumeSlot};
    use wang_core::Type;

    const SCOPE: &str = include_str!("support/typed_unit_exercise_scope.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format": "wanglib/1", "abi": 3, "name": "probe", "version": "1",
            "entry": "entry.wang", "files": [{"name": "entry.wang", "source": SCOPE}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    fn check(p: &CheckedProject, observer: &str, token_name: &str) -> Vec<ExprId> {
        let parent = &p.functions[&format!("m{}::parent", p.entry)];
        let scope = p.async_scope_parent(&parent.key).unwrap();
        assert!(scope.matches(p));
        assert_eq!(scope.parent_slots(), [0, 3, 2]);
        assert_eq!(scope.owner_slot(), Some(1));
        let body = executable_body(p, parent).unwrap().unwrap();
        let (send, receiver, start, operand) = scope.handoff(body).unwrap();
        let [Stmt::Let {
            name,
            mutable: false,
            init,
            ..
        }, Stmt::Expr(sent)] = parent.body.as_ref().unwrap().stmts.as_slice()
        else {
            panic!("expected let then Send")
        };
        let transfer = Call::lower(sent, &p.resolutions[sent.id as usize]).unwrap();
        let CallTarget::BuiltinMethod {
            name: "Send",
            receiver: sender,
        } = transfer.target
        else {
            panic!("not the checked handoff channel")
        };
        let [arg] = transfer.arguments() else {
            panic!("missing sent handle")
        };
        assert_eq!(name, observer);
        assert!(matches!(&arg.kind, ExprKind::Ident(n) if n == name));
        assert_eq!(
            (sent.id, sender.id, init.id, arg.id),
            (send.id, receiver.id, start.id, operand.id)
        );
        assert_ne!(operand.id, start.id);
        assert!(scope.matches_delivery(send.id, receiver.id, start.id, operand.id));
        assert!(!scope.matches_delivery(send.id, receiver.id, start.id, start.id));
        assert!(p.async_start(operand.id).is_none());
        let child = p.async_start(start.id).unwrap();
        assert_eq!(child.target, scope.child_key());
        assert_eq!(child.result, AsyncOutput::Unit);
        let plan = p.continuation(&child.target).unwrap();
        assert_eq!(
            plan.slots,
            [
                ResumeSlot::Task,
                ResumeSlot::RetainedArc,
                ResumeSlot::Channel
            ]
        );
        assert!(plan
            .unit_await
            .as_ref()
            .unwrap()
            .matches(p, &p.functions[&child.target], plan));

        let driver = &p.functions[&format!("m{}::exercise_scope", p.entry)];
        assert!(p.is_async_driver(&driver.key));
        let main = &p.functions[&p.main_key().unwrap()];
        let modes = &main.body.as_ref().unwrap().stmts;
        assert_eq!(modes.len(), 3);
        for (mode, stmt) in modes.iter().enumerate() {
            let Stmt::Expr(call) = stmt else {
                panic!("missing mode")
            };
            assert!(p.is_async_driver_call(call.id, driver.module, &driver.name));
            let ExprKind::Call { args, .. } = &call.kind else {
                panic!("expected driver call")
            };
            assert!(matches!(args[0].kind, ExprKind::Int(n) if n == mode as i64));
        }

        let stmts = &driver.body.as_ref().unwrap().stmts;
        let binding = |expected: &str| {
            stmts
                .iter()
                .enumerate()
                .find_map(|(i, stmt)| match stmt {
                    Stmt::Let {
                        name,
                        mutable: false,
                        init,
                        ..
                    } if name == expected => Some((i, init)),
                    _ => None,
                })
                .unwrap()
        };
        let (_, create) = binding("children");
        let (_, token) = binding(token_name);
        assert!(
            matches!(&p.resolutions[token.id as usize],Res::Builtin{name} if name=="Cancel.Token")
        );
        let (index, receive) = binding("child");
        assert_eq!(
            p.async_scope_for_receive(receive.id).unwrap().parent_key(),
            parent.key
        );
        let Stmt::If {
            then_block,
            else_block: Some(other),
            ..
        } = &stmts[index - 1]
        else {
            panic!("both launch modes must converge at Receive")
        };
        let mut ids = vec![
            start.id,
            send.id,
            receiver.id,
            operand.id,
            create.id,
            token.id,
            receive.id,
        ];
        let mut previous = None;
        for (branch, builtin) in [
            (then_block, "Task.LaunchWith"),
            (other, "Task.LaunchScoped"),
        ] {
            let [Stmt::Assign { value, .. }] = branch.stmts.as_slice() else {
                panic!("one parent launch per branch")
            };
            let launch = Call::lower(value, &p.resolutions[value.id as usize]).unwrap();
            assert!(matches!(launch.target, CallTarget::Builtin(name) if name == builtin));
            let edge = scope.launch(value.id).unwrap();
            let args = launch.arguments();
            let worker = if builtin == "Task.LaunchWith" {
                let actual = &args[0];
                assert_eq!(p.types[actual.id as usize], Type::Cancellation);
                assert!(matches!(&actual.kind, ExprKind::Ident(n) if n == token_name));
                assert_eq!(edge.token(), Some(actual.id));
                assert_ne!(actual.id, token.id);
                ids.push(actual.id);
                &args[1]
            } else {
                assert_eq!(edge.token(), None);
                &args[0]
            };
            assert!(
                matches!(&p.resolutions[worker.id as usize], Res::FnRef {module, name}
                if *module == parent.module && name == &parent.name)
            );
            assert_eq!(edge.worker_ref(), worker.id);
            assert!(scope.matches_launch(value.id, worker.id));
            assert!(scope.matches_handoff(create.id, value.id, receive.id));
            assert_eq!(
                p.async_scope_for_launch(value.id).unwrap().parent_key(),
                parent.key
            );
            if let Some((other_call, other_ref)) = previous {
                assert!(!scope.matches_launch(value.id, other_ref));
                assert!(!scope.matches_launch(other_call, worker.id));
            }
            previous = Some((value.id, worker.id));
            ids.extend([value.id, worker.id]);
        }
        assert_eq!(
            ids.iter().collect::<std::collections::HashSet<_>>().len(),
            ids.len()
        );
        ids
    }

    let bytes = encode_for(&build(SCOPE), "server").unwrap();
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.files.len(), 1);
    // A virtual module in a byte-only archive, with no companion source checkout.
    header.entry = "cold-scope/driver.wang".into();
    header.files[0].name = header.entry.clone();
    let original = open_bytes(&image(&header)).unwrap();
    let ids = check(&original.program, "child", "token");
    header.files[0].source = format!("fn extra() -> int {{ return 5; }}\n{SCOPE}")
        .replace("let child = suspended(", "let handle = suspended(")
        .replace("children.Send(child)", "children.Send(handle)")
        .replace("let token =", "let signal =")
        .replace("LaunchWith(token,", "LaunchWith(signal,")
        .replace("token.Cancel()", "signal.Cancel()");
    let rebound = open_bytes(&image(&header)).unwrap();
    let fresh = check(&rebound.program, "handle", "signal");
    assert!(ids.iter().zip(&fresh).all(|(old, new)| old != new));

    for (before, after) in [
        ("let child = suspended(", "var child = suspended("),
        ("Arc.New(77)", "Arc.New(77 as int16)"),
        ("Arc.New(77)", "Arc.New(77 as int32)"),
        (
            "let owner = Arc.New(77);",
            "let origin = Arc.New(77); let owner = origin;",
        ),
        ("children.Send(child)", "children.Send(target)"),
        (
            "children.Send(child)",
            "let alias = child; children.Send(alias)",
        ),
        ("LaunchWith(token,", "LaunchWith(Cancel.Token(),"),
        ("Task.LaunchScoped(parent,", "Task.Launch(parent,"),
        (
            "Channel<Task> = Channel.Create(1)",
            "Channel<Task> = Channel.Create(2)",
        ),
    ] {
        header.files[0].source = SCOPE.replace(before, after);
        assert_ne!(header.files[0].source, SCOPE);
        let error = open_bytes(&image(&header)).err().expect(after);
        assert!(error.contains("E_ASYNC_UNPROVEN"), "{after}: {error}");
    }
    header.files.clear();
    let error = open_bytes(&image(&header)).err().expect("missing source");
    assert!(error.contains("bundle is missing entry"), "{error}");
    assert_eq!(check(&original.program, "child", "token"), ids);
}

#[test]
fn cold_drain_reproves_one_nested_start_before_its_announcement() {
    use wang_core::ast::{Expr, ExprId, ExprKind, Stmt};
    use wang_core::ir::{Call, CallTarget, ResumeEdge, ResumePc, ResumeSlot};

    const DRAIN: &str = include_str!("support/typed_unit_scope_drain.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format":"wanglib/1", "abi":3, "name":"probe", "version":"1",
            "entry":"entry.wang", "files":[{"name":"entry.wang", "source":DRAIN}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    fn call<'a>(p: &'a CheckedProject, e: &'a Expr) -> Call<'a> {
        Call::lower(e, &p.resolutions[e.id as usize]).unwrap()
    }

    fn check(p: &CheckedProject, prefix: &str) -> Vec<ExprId> {
        let key = |role: &str| format!("m{}::{prefix}_{role}", p.entry);
        let scope = &p.functions[&key("scope")];
        let parent = &p.functions[&key("parent")];
        let leaf = &p.functions[&key("leaf")];
        let proof = p.async_drain_for(&scope.key).unwrap();
        assert!(proof.matches(p));
        assert_eq!(proof.scope_key(), scope.key);
        assert_eq!(proof.parent_key(), parent.key);
        assert_eq!(proof.leaf_key(), leaf.key);
        for f in [parent, leaf] {
            assert_eq!(p.async_drain_for(&f.key).unwrap().scope_key(), scope.key);
        }

        let main = &p.functions[&p.main_key().unwrap()];
        let [.., Stmt::Let { init: target, .. }, Stmt::Expr(ready), Stmt::Expr(launch), Stmt::Expr(received), _, _] =
            main.body.as_ref().unwrap().stmts.as_slice()
        else {
            panic!("missing target/ready/scope/announcement sequence")
        };
        let job = call(p, launch);
        assert!(matches!(
            job.target,
            CallTarget::Builtin("Task.LaunchScoped")
        ));
        let worker = &job.arguments()[0];
        assert!(
            matches!(&p.resolutions[worker.id as usize], Res::FnRef {module, name}
            if *module == scope.module && name == &scope.name)
        );
        assert_eq!(proof.worker_ref(), worker.id);
        let gate = &call(p, target).arguments()[2];
        assert!(matches!(&gate.kind, ExprKind::Ident(n) if n == "gate"));
        assert_eq!(proof.target_gate(), gate.id);
        let ready_recv = &call(p, ready).arguments()[0];
        let announce_recv = &call(p, received).arguments()[0];

        let [Stmt::Expr(parent_start)] = scope.body.as_ref().unwrap().stmts.as_slice() else {
            panic!("expected one discarded parent handle")
        };
        let Stmt::If { then_block, .. } = &parent.body.as_ref().unwrap().stmts[2] else {
            panic!("missing Ready projection branch")
        };
        let [Stmt::Expr(leaf_start), Stmt::Expr(announce)] = then_block.stmts.as_slice() else {
            panic!("expected one start then one announcement")
        };
        let [capture] = call(p, leaf_start).arguments() else {
            panic!("leaf arity")
        };
        assert!(matches!(&capture.kind, ExprKind::Ident(name) if name == &parent.params[1].0));
        let CallTarget::BuiltinMethod {
            name: "TrySend",
            receiver,
        } = call(p, announce).target
        else {
            panic!("not a channel announcement")
        };
        assert!(matches!(&receiver.kind, ExprKind::Ident(name) if name == &parent.params[2].0));

        let mut ids = vec![worker.id, gate.id, capture.id, receiver.id];
        for (id, expr) in [
            (proof.target_launch(), target),
            (proof.ready_receive(), ready_recv),
            (proof.launch(), launch),
            (proof.receive(), announce_recv),
            (proof.parent_start(), parent_start),
            (proof.leaf_start(), leaf_start),
            (proof.announce(), announce),
        ] {
            assert_eq!(id, expr.id);
            assert_eq!(p.async_drain_site(id).unwrap().scope_key(), scope.key);
            ids.push(id);
        }
        // PC1 waits on slot 0 in each frame. Only the resumed child edge
        // forwards the parent's distinct slot 1 to the leaf.
        for (start, f, targets) in [(parent_start, parent, 0x30000), (leaf_start, leaf, 0x10000)] {
            let edge = p.async_start(start.id).unwrap();
            assert_eq!(edge.target, f.key);
            assert_eq!(edge.result, AsyncOutput::Unit);
            let plan = p.continuation(&f.key).unwrap();
            let [site] = plan.sites.as_slice() else {
                panic!("single wait")
            };
            assert_eq!(
                (site.pc, site.task_slot, site.edge),
                (ResumePc::FIRST, 0, ResumeEdge::Stop)
            );
            assert_eq!(plan.packed_targets(), targets);
            let unit = plan.unit_await.as_ref().unwrap();
            assert!(unit.matches(p, f, plan));
            assert_eq!(unit.binding, f.params[0].0);
            assert_eq!(unit.await_id, site.await_id);
            if f.key == parent.key {
                assert_eq!(
                    plan.slots,
                    [ResumeSlot::Task, ResumeSlot::Task, ResumeSlot::Channel]
                );
                assert_eq!(
                    (proof.await_id(), proof.operand()),
                    (unit.await_id, unit.operand)
                );
            } else {
                assert_eq!(plan.slots, [ResumeSlot::Task]);
            }
            ids.extend([unit.await_id, unit.operand]);
        }
        assert_eq!(
            ids.iter().collect::<std::collections::HashSet<_>>().len(),
            ids.len()
        );
        ids
    }

    let bytes = encode_for(&build(DRAIN), "server").unwrap();
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.files.len(), 1);
    header.entry = "cold-drain/main.wang".into();
    header.files[0].name = header.entry.clone();
    let original = open_bytes(&image(&header)).unwrap();
    let old = check(&original.program, "drain");
    header.files[0].source =
        format!("fn extra() -> int {{ return 5; }}\n{DRAIN}").replace("drain_", "next_");
    let next = open_bytes(&image(&header)).unwrap();
    let fresh = check(&next.program, "next");
    assert!(old.iter().zip(&fresh).all(|(a, b)| a != b));
    let old_key = format!("m{}::drain_scope", original.program.entry);
    assert!(!original
        .program
        .async_drain_for(&old_key)
        .unwrap()
        .matches(&next.program));

    // Admission only. No VM is created, and no invalid input is installed.
    let source = DRAIN.replace("\r\n", "\n");
    for (before, after) in [
        ("drain_leaf(target);", "drain_leaf(started);"),
        ("if ready {", "if !ready {"),
        (
            "drain_leaf(target);\n        announced.TrySend(1);",
            "announced.TrySend(1); drain_leaf(target);",
        ),
        (
            "announced.TrySend(1);",
            "announced.TrySend(1); announced.TrySend(1);",
        ),
        (
            "let announced: Channel<int> = Channel.Create(1);",
            "let announced: Channel<int> = Channel.Create(2);",
        ),
        ("Task.LaunchScoped(drain_scope,", "Task.Launch(drain_scope,"),
        (
            "drain_scope, started, target,",
            "drain_scope, target, started,",
        ),
    ] {
        header.files[0].source = source.replace(before, after);
        assert_ne!(header.files[0].source, source);
        let error = open_bytes(&image(&header)).err().expect(after);
        assert!(error.contains("E_ASYNC_UNPROVEN"), "{after}: {error}");
    }
    header.files.clear();
    let error = open_bytes(&image(&header)).err().expect("missing source");
    assert!(error.contains("bundle is missing entry"), "{error}");
    assert_eq!(check(&original.program, "drain"), old);
}

#[test]
fn cold_failure_reproves_two_ordered_observers_and_independent_releases() {
    use wang_core::ast::{Expr, ExprId, ExprKind, Stmt};
    use wang_core::ir::{Call, CallTarget, ResumeEdge, ResumePc, ResumeSlot};

    const FAILURE: &str = include_str!("support/typed_unit_scope_failure.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format":"wanglib/1", "abi":3, "name":"probe", "version":"1",
            "entry":"entry.wang", "files":[{"name":"entry.wang", "source":FAILURE}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    fn call<'a>(p: &'a CheckedProject, e: &'a Expr) -> Call<'a> {
        Call::lower(e, &p.resolutions[e.id as usize]).unwrap()
    }
    fn receiver<'a>(p: &'a CheckedProject, e: &'a Expr, method: &str, local: &str) -> &'a Expr {
        let CallTarget::BuiltinMethod { name, receiver } = call(p, e).target else {
            panic!("missing method {local}.{method}")
        };
        assert_eq!(name, method);
        assert!(matches!(&receiver.kind, ExprKind::Ident(n) if n == local));
        receiver
    }
    fn ready_effect(body: &[Stmt]) -> &Expr {
        let [_, _, Stmt::If {
            then_block,
            else_block: None,
            ..
        }] = body
        else {
            panic!("missing Ready-only effect")
        };
        let [Stmt::Expr(effect)] = then_block.stmts.as_slice() else {
            panic!("one effect")
        };
        effect
    }

    fn check(p: &CheckedProject) -> Vec<ExprId> {
        let role = |name: &str| &p.functions[&format!("m{}::{name}", p.entry)];
        let driver = role("exercise_failure");
        let scope = role("failure_tree");
        let parent = role("resumed_parent");
        let leaf = role("nested_panic");
        let sibling = role("unaffected");
        let f = p.async_failure_for(&scope.key).unwrap();
        assert!(f.matches(p));
        for (key, worker) in [
            (f.scope_key(), scope),
            (f.parent_key(), parent),
            (f.leaf_key(), leaf),
            (f.sibling_key(), sibling),
        ] {
            assert_eq!(key, worker.key);
            assert_eq!(p.async_failure_for(key), Some(f));
            assert!(p.async_drain_for(key).is_none());
        }
        let [Stmt::Expr(invoke)] = role("main").body.as_ref().unwrap().stmts.as_slice() else {
            panic!("one private driver call")
        };
        assert_eq!(f.driver_key(), driver.key);
        assert_eq!(f.driver_call(), invoke.id);
        assert!(p.is_async_driver_call(invoke.id, driver.module, &driver.name));
        assert!(p.async_failure_for(&driver.key).is_none());

        // Reconcile the proof with statement order, not with another copy of its IDs.
        let [_, _, _, _, _, _, Stmt::Let { init: target, .. }, Stmt::Expr(ready), Stmt::Let { init: launch, .. }, Stmt::Let {
            name: a,
            init: first,
            ..
        }, Stmt::Let {
            name: b,
            init: second,
            ..
        }, _, _, Stmt::Expr(release), _, _, _, _, _, Stmt::Expr(other_release), ..] =
            driver.body.as_ref().unwrap().stmts.as_slice()
        else {
            panic!("missing ordered handoff or releases")
        };
        assert_eq!((a.as_str(), b.as_str()), ("branch", "sibling"));
        let gate = &call(p, target).arguments()[2];
        assert!(matches!(&gate.kind, ExprKind::Ident(n) if n == "gate"));
        assert_eq!(f.target_gate(), gate.id);
        let seen = &call(p, ready).arguments()[0];
        receiver(p, seen, "Receive", "ready");
        receiver(p, first, "Receive", "children");
        receiver(p, second, "Receive", "children");
        receiver(p, release, "Send", "gate");
        receiver(p, other_release, "Send", "siblings");

        let [Stmt::Expr(send_a), Stmt::Expr(send_b)] =
            scope.body.as_ref().unwrap().stmts.as_slice()
        else {
            panic!("two publications")
        };
        let start = &call(p, send_a).arguments()[0];
        let ordinary = &call(p, send_b).arguments()[0];
        let hosts = [send_a, send_b].map(|send| receiver(p, send, "Send", "children").id);
        assert_eq!(f.receivers(), hosts);
        for (i, send) in [send_a, send_b].into_iter().enumerate() {
            let args = [start.id, ordinary.id];
            assert!(f.matches_delivery(send.id, hosts[i], args[i]));
            assert!(!f.matches_delivery(send.id, hosts[1 - i], args[i]));
            assert!(!f.matches_delivery(send.id, hosts[i], args[1 - i]));
        }
        for (job, reference, worker) in [
            (launch, f.worker_ref(), scope),
            (ordinary, f.sibling_ref(), sibling),
        ] {
            let scoped = call(p, job);
            assert!(matches!(
                scoped.target,
                CallTarget::Builtin("Task.LaunchScoped")
            ));
            assert_eq!(reference, scoped.arguments()[0].id);
            assert!(
                matches!(&p.resolutions[reference as usize], Res::FnRef {module, name}
                if *module == worker.module && name == &worker.name)
            );
            assert!(p.async_start(job.id).is_none());
        }
        assert!(p.continuation(&sibling.key).is_none());
        assert!(
            matches!(&call(p, ordinary).arguments()[1].kind, ExprKind::Ident(n) if n == &scope.params[2].0)
        );
        let child = ready_effect(&parent.body.as_ref().unwrap().stmts);
        assert!(
            matches!(&call(p, child).arguments()[0].kind, ExprKind::Ident(n) if n == &parent.params[1].0)
        );
        let effect = ready_effect(&leaf.body.as_ref().unwrap().stmts);
        assert!(matches!(
            call(p, effect).target,
            CallTarget::Builtin("Panic")
        ));

        let mut ids = vec![
            invoke.id,
            gate.id,
            f.worker_ref(),
            f.sibling_ref(),
            hosts[0],
            hosts[1],
        ];
        assert!(ids.iter().all(|&id| p.async_failure_site(id).is_none()));
        for (id, expr) in [
            (f.target_launch(), target),
            (f.ready_receive(), seen),
            (f.launch(), launch),
            (f.sends()[0], send_a),
            (f.parent_start(), start),
            (f.leaf_start(), child),
            (f.sends()[1], send_b),
            (f.sibling_launch(), ordinary),
            (f.receives()[0], first),
            (f.receives()[1], second),
            (f.release(), release),
            (f.sibling_release(), other_release),
        ] {
            assert_eq!(id, expr.id);
            assert_eq!(p.async_failure_site(id), Some(f));
            ids.push(id);
        }
        for (expr, worker, slots) in [(start, parent, 2), (child, leaf, 1)] {
            let edge = p.async_start(expr.id).unwrap();
            assert_eq!(edge.target, worker.key);
            assert_eq!(edge.result, AsyncOutput::Unit);
            let plan = p.continuation(&worker.key).unwrap();
            assert_eq!(plan.slots, vec![ResumeSlot::Task; slots]);
            let [site] = plan.sites.as_slice() else {
                panic!("one continuation site")
            };
            assert_eq!(
                (site.pc, site.task_slot, site.edge),
                (ResumePc::FIRST, 0, ResumeEdge::Stop)
            );
            let unit = plan.unit_await.as_ref().unwrap();
            assert!(unit.matches(p, worker, plan));
            assert_eq!(unit.binding, worker.params[0].0);
            if worker.key == parent.key {
                assert_eq!((f.await_id(), f.operand()), (unit.await_id, unit.operand));
            }
            ids.extend([unit.await_id, unit.operand]);
        }
        assert_eq!(
            ids.iter().collect::<std::collections::HashSet<_>>().len(),
            ids.len()
        );
        ids
    }

    let bytes = encode_for(&build(FAILURE), "server").unwrap();
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.files.len(), 1);
    header.entry = "cold-failure/main.wang".into();
    header.files[0].name = header.entry.clone();
    let original = open_bytes(&image(&header)).unwrap();
    let old = check(&original.program);
    // Same role names, different expression IDs. Old certificates cannot carry over.
    header.files[0].source = format!("fn extra() -> int {{ return 5; }}\n{FAILURE}");
    let next = open_bytes(&image(&header)).unwrap();
    let fresh = check(&next.program);
    assert!(old.iter().zip(&fresh).all(|(a, b)| a != b));
    let key = format!("m{}::failure_tree", original.program.entry);
    assert!(!original
        .program
        .async_failure_for(&key)
        .unwrap()
        .matches(&next.program));

    // Admission only: never install a mutated graph or execute its task bodies.
    let source = FAILURE.replace("\r\n", "\n");
    for (before, after) in [
        ("children.Send(resumed_parent(first, target));\n    children.Send(Task.LaunchScoped(unaffected, siblings));",
         "children.Send(Task.LaunchScoped(unaffected, siblings)); children.Send(resumed_parent(first, target));"),
        ("let branch = children.Receive();\n    let sibling = children.Receive();",
         "let sibling = children.Receive(); let branch = children.Receive();"),
        ("Channel.Create(2)", "Channel.Create(1)"),
        ("Task.LaunchScoped(unaffected,", "Task.Launch(unaffected,"),
        ("stable, target, siblings, children", "stable, target, gate, children"),
        ("nested_panic(target);", "nested_panic(first);"),
        ("if ok {\n        Panic", "if !ok {\n        Panic"),
    ] {
        header.files[0].source = source.replace(before, after);
        assert_ne!(header.files[0].source, source);
        let error = open_bytes(&image(&header)).err().expect(after);
        assert!(error.contains("E_ASYNC_UNPROVEN"), "{after}: {error}");
    }
    header.files.clear();
    let error = open_bytes(&image(&header)).err().expect("missing source");
    assert!(error.contains("bundle is missing entry"), "{error}");
    assert_eq!(check(&original.program), old);
}

#[test]
fn cold_ancestor_rebinds_the_parent_observer_but_rejects_an_ancestor_await() {
    use wang_core::ast::{BinOp, Expr, ExprId, ExprKind, Stmt, UnOp};
    use wang_core::ir::{Call, CallTarget, ResumeEdge, ResumePc, ResumeSlot};

    const ANCESTOR: &str = include_str!("support/typed_unit_scope_ancestor.wang.txt");
    if !TYPED_ASYNC_ENABLED {
        let bytes = image(&serde_json::json!({
            "format":"wanglib/1", "abi":3, "name":"probe", "version":"1",
            "entry":"entry.wang", "files":[{"name":"entry.wang", "source":ANCESTOR}]
        }));
        let error = open_bytes(&bytes).err().unwrap();
        assert!(
            error.starts_with(".wanglib ABI 3 is not supported"),
            "{error}"
        );
        return;
    }

    fn call<'a>(p: &'a CheckedProject, e: &'a Expr) -> Call<'a> {
        Call::lower(e, &p.resolutions[e.id as usize]).unwrap()
    }

    fn check(p: &CheckedProject) -> Vec<ExprId> {
        let role = |name: &str| &p.functions[&format!("m{}::{name}", p.entry)];
        let scope = role("ancestor_parent");
        let child = role("constrained");
        let driver = role("exercise_ancestor");
        let a = p.async_ancestor_for(&scope.key).unwrap();
        assert!(a.matches(p));
        assert_eq!(a.scope_key(), scope.key);
        assert_eq!(a.child_key(), child.key);
        assert_eq!(
            p.async_ancestor_for(&child.key).unwrap().scope_key(),
            scope.key
        );
        assert!(p.async_ancestor_for(&driver.key).is_none());
        let [Stmt::Expr(invoke)] = role("main").body.as_ref().unwrap().stmts.as_slice() else {
            panic!("one root call")
        };
        assert_eq!(
            (a.driver_key(), a.driver_call()),
            (driver.key.as_str(), invoke.id)
        );
        assert!(p.is_async_driver_call(invoke.id, driver.module, &driver.name));

        // The driver sends the actual parent handle. Its callback, not the
        // driver's subsequent child observer, supplies the child's slot 1.
        let [_, _, _, _, _, Stmt::Let {
            name, init: launch, ..
        }, Stmt::Expr(publish), Stmt::Let { init: received, .. }, _, _, Stmt::Expr(assertion), _] =
            driver.body.as_ref().unwrap().stmts.as_slice()
        else {
            panic!("missing parent publication and child observation")
        };
        let job = call(p, launch);
        assert!(matches!(
            job.target,
            CallTarget::Builtin("Task.LaunchScoped")
        ));
        assert_eq!(job.arguments()[0].id, a.worker_ref());
        assert!(matches!(&p.resolutions[a.worker_ref() as usize],
            Res::FnRef {module, name} if *module == scope.module && name == &scope.name));
        assert!(matches!(&call(p, publish).arguments()[0].kind, ExprKind::Ident(n) if n == name));
        let answer = &call(p, assertion).arguments()[0];
        let [Stmt::Let {
            name: own,
            init: observed,
            ..
        }, Stmt::Expr(send)] = scope.body.as_ref().unwrap().stmts.as_slice()
        else {
            panic!("expected self receive then child delivery")
        };
        let delivery = call(p, send);
        let CallTarget::BuiltinMethod {
            name: "Send",
            receiver,
        } = delivery.target
        else {
            panic!("expected observer Send")
        };
        let [start] = delivery.arguments() else {
            panic!("expected a single child")
        };
        assert!(a.matches_delivery(send.id, receiver.id, start.id));
        assert!(!a.matches_delivery(publish.id, receiver.id, start.id));
        assert!(matches!(&call(p, start).arguments()[1].kind, ExprKind::Ident(n) if n == own));
        let edge = p.async_start(start.id).unwrap();
        assert_eq!(edge.target, child.key);
        assert_eq!(edge.result, AsyncOutput::Unit);

        let [Stmt::Let { init: wait, .. }, Stmt::Let { name: ready, .. }, Stmt::Let {
            name: joined,
            init: join,
            ..
        }, Stmt::If { cond, .. }] = child.body.as_ref().unwrap().stmts.as_slice()
        else {
            panic!("expected one Ready projection and a synchronous Join")
        };
        let ExprKind::Await(task) = &wait.kind else {
            panic!("missing wait")
        };
        let plan = p.continuation(&child.key).unwrap();
        assert_eq!(
            plan.slots,
            [ResumeSlot::Task, ResumeSlot::Task, ResumeSlot::Channel]
        );
        let [site] = plan.sites.as_slice() else {
            panic!("Join must not add a second PC")
        };
        assert_eq!(
            (site.pc, site.task_slot, site.edge),
            (ResumePc::FIRST, 0, ResumeEdge::Stop)
        );
        let unit = plan.unit_await.as_ref().unwrap();
        assert!(unit.matches(p, child, plan));
        assert_eq!((a.await_id(), a.operand()), (wait.id, task.id));
        assert_eq!((unit.await_id, unit.operand), (wait.id, task.id));
        let CallTarget::BuiltinMethod {
            name: "Join",
            receiver: ancestor,
        } = call(p, join).target
        else {
            panic!("ancestor must be an ordinary Join receiver")
        };
        assert_eq!(a.join_receiver(), ancestor.id);
        assert!(matches!(&ancestor.kind, ExprKind::Ident(n) if n == &child.params[1].0));
        let ExprKind::Binary {
            op: BinOp::And,
            left,
            right,
        } = &cond.kind
        else {
            panic!("Ready && !joined")
        };
        assert!(matches!(&left.kind, ExprKind::Ident(n) if n == ready));
        assert!(matches!(&right.kind, ExprKind::Unary {op:UnOp::Not, expr}
            if matches!(&expr.kind, ExprKind::Ident(n) if n == joined)));

        let mut ids = vec![
            invoke.id,
            a.worker_ref(),
            receiver.id,
            wait.id,
            task.id,
            ancestor.id,
        ];
        for (id, expr) in [
            (a.launch(), launch),
            (a.self_send(), publish),
            (a.self_receive(), observed),
            (a.send(), send),
            (a.start(), start),
            (a.receive(), received),
            (a.join(), join),
            (a.answer_receive(), answer),
        ] {
            assert_eq!(id, expr.id);
            assert_eq!(p.async_ancestor_site(id).unwrap().scope_key(), scope.key);
            ids.push(id);
        }
        assert_eq!(
            ids.iter().collect::<std::collections::HashSet<_>>().len(),
            ids.len()
        );
        ids
    }

    let bytes = encode_for(&build(ANCESTOR), "server").unwrap();
    let mut header: LibHeader = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    assert_eq!(header.files.len(), 1);
    header.entry = "cold-ancestor/main.wang".into();
    header.files[0].name = header.entry.clone();
    let original = open_bytes(&image(&header)).unwrap();
    let old = check(&original.program);
    header.files[0].source = format!("fn extra() -> int {{ return 5; }}\n{ANCESTOR}");
    let next = open_bytes(&image(&header)).unwrap();
    let fresh = check(&next.program);
    assert!(old.iter().zip(&fresh).all(|(x, y)| x != y));
    let key = format!("m{}::ancestor_parent", original.program.entry);
    assert!(!original
        .program
        .async_ancestor_for(&key)
        .unwrap()
        .matches(&next.program));

    // Admission only; no VM or task is created. A well-typed second await
    // must name the ancestor edge itself, not the first legal suspension.
    let source = ANCESTOR.replace("let b = ancestor.Join();",
        "let outcome_b = await ancestor; let b = match (outcome_b) { TaskOutcome.Ready() => true, TaskOutcome.Cancelled() => false, TaskOutcome.Failed() => false };");
    let (row, text) = source
        .lines()
        .enumerate()
        .find(|(_, s)| s.contains("await ancestor"))
        .unwrap();
    let col = text.find("await ancestor").unwrap() + 1;
    header.files[0].source = source;
    let error = open_bytes(&image(&header)).err().expect("ancestor await");
    assert!(error.contains("[E_ASYNC_ANCESTOR]"), "{error}");
    assert!(!error.contains("E_ASYNC_UNPROVEN"), "{error}");
    assert!(
        error.contains(&format!("main.wang:{}:{col}\n", row + 1)),
        "{error}"
    );
    let underline = "^".repeat("await ancestor".len());
    assert!(
        error
            .lines()
            .any(|line| line.trim_end().ends_with(&underline)
                && line.matches('^').count() == underline.len()),
        "{error}"
    );

    for (before, after) in [
        ("selves.Send(scope);", "selves.Send(stable);"),
        ("ancestor.Join();", "ready.Join();"),
        (
            "constrained(ready, own, answer)",
            "constrained(ready, ready, answer)",
        ),
    ] {
        header.files[0].source = ANCESTOR.replace(before, after);
        assert_ne!(header.files[0].source, ANCESTOR);
        let error = open_bytes(&image(&header)).err().expect(after);
        assert!(error.contains("E_ASYNC_UNPROVEN"), "{after}: {error}");
    }
    header.files.clear();
    let error = open_bytes(&image(&header)).err().expect("missing source");
    assert!(error.contains("bundle is missing entry"), "{error}");
    assert_eq!(check(&original.program), old);
}
