//! One checked parent-to-leaf edge, not a general permission to start
//! continuations inside a callback. The native scheduler separately enforces
//! current-task identity and a live Ready delivery during the invocation.
use super::*;
use wang_core::ir::{AsyncDrain, AsyncOutput};

pub(super) enum Pending {
    // Main retains the evaluated gate. Only failure at its authorized
    // target/launch/receiver sequence can wake the independent dependency.
    Root {
        gate: Value,
        next: u32,
    },
    Pair {
        gate: Option<Value>,
        sibling: Option<Value>,
        next: u32,
    },
    Selection {
        gates: [Option<Value>; 3],
        seed: Option<Value>,
        selected: Option<Value>,
        next: u32,
    },
    Scheduled(u32),
    // A certified root binding can survive non-consuming status checks.
    // Only the actual start statement may convert it into a wait.
    Timer(u32, Value),
    ObserveTimer(u32, Value),
    LocalStart(u32),
    LocalJoin {
        join: u32,
        receipt: u32,
        task: Value,
        channel: Value,
    },
    LocalReceive(u32, Value),
    LocalReport(u32, Value),
    SelectStep(u32),
    Ancestor(u32),
    Publish(u32),
    Start(u32),
    Announce(u32),
}

impl Pending {
    pub(super) fn entry(
        project: &CheckedProject,
        worker: &FnDef,
        resume: Option<Option<usize>>,
    ) -> Result<Option<Self>, String> {
        if let Some(s) = project.async_scheduled_for(&worker.key) {
            if !s.matches(project) {
                return Err("invalid scheduled proof".into());
            }
            return match resume {
                None if worker.key == s.parent_key() => Ok(Some(Self::Scheduled(s.child_start()))),
                Some(Some(1..=3)) | None if worker.key == s.child_key() && worker.is_async => {
                    Ok(None)
                }
                _ => Err("unexpected scheduled callback or PC".into()),
            };
        }
        if let Some(s) = project.async_select_scope_for(&worker.key) {
            if !s.matches(project) {
                return Err("stale scoped selection proof".into());
            }
            return match resume {
                None if worker.key == s.scope_key() => Ok(Some(Self::SelectStep(s.take_seed()))),
                Some(Some(1)) if worker.key == s.child_key() => {
                    Ok(Some(Self::SelectStep(s.marker())))
                }
                Some(Some(2..=4)) | None if worker.key == s.child_key() && worker.is_async => {
                    Ok(None)
                }
                _ => Err("invalid seeded scope entry".into()),
            };
        }
        if let Some(edge) = project.async_ancestor_for(&worker.key) {
            if !edge.matches(project) {
                return Err("invalid checked ancestor proof".into());
            }
            return match resume {
                None if worker.key == edge.scope_key() => {
                    Ok(Some(Self::Ancestor(edge.self_receive())))
                }
                Some(Some(1)) if worker.key == edge.child_key() => {
                    Ok(Some(Self::Ancestor(edge.join())))
                }
                None if worker.is_async => Ok(None),
                _ => Err("unexpected ancestor callback or PC".into()),
            };
        }
        if let Some(pair) = project.async_failure_for(&worker.key) {
            if !pair.matches(project) {
                return Err("invalid checked failure tree".into());
            }
            return match resume {
                None if worker.key == pair.scope_key() => Ok(Some(Self::Publish(pair.sends()[0]))),
                Some(Some(1)) if worker.key == pair.parent_key() => {
                    Ok(Some(Self::Start(pair.leaf_start())))
                }
                Some(Some(1)) if worker.key == pair.leaf_key() => Ok(None),
                None if worker.key == pair.sibling_key() || worker.is_async => Ok(None),
                _ => Err("invalid failure tree callback or PC".into()),
            };
        }
        let Some(edge) = project.async_drain_for(&worker.key) else {
            return Ok(None);
        };
        if !edge.matches(project) {
            return Err("invalid checked nested drain".into());
        }
        match resume {
            None if worker.key == edge.scope_key() => Ok(Some(Self::Start(edge.parent_start()))),
            Some(Some(1)) if worker.key == edge.parent_key() => {
                Ok(Some(Self::Start(edge.leaf_start())))
            }
            Some(Some(1)) if worker.key == edge.leaf_key() => Ok(None),
            // The ordinary definition of a resume-only body is a refusal
            // stub, not an additional start site.
            None if worker.is_async => Ok(None),
            _ => Err("unexpected nested drain entry or PC".into()),
        }
    }
}

impl AotCompiler<'_> {
    pub(super) fn close_drain_gate(&mut self, b: &mut FunctionBuilder, state: &FnState) {
        match &state.drain {
            Some(Pending::Root { gate, .. }) => {
                self.call_runtime(b, self.runtime.channel_close, &[*gate]);
            }
            Some(Pending::Selection { gates, .. }) => {
                for &gate in gates.iter().flatten() {
                    self.call_runtime(b, self.runtime.channel_close, &[gate]);
                }
            }
            Some(Pending::Pair { gate, sibling, .. }) => {
                for value in [*gate, *sibling].into_iter().flatten() {
                    self.call_runtime(b, self.runtime.channel_close, &[value]);
                }
            }
            _ => {}
        }
    }

    pub(super) fn emit_drain_call(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        source: &Expr,
        plan: Call<'_>,
        edge: &AsyncDrain,
    ) -> Result<Value, String> {
        let id = source.id;
        if !edge.matches(self.program) {
            return Err("invalid checked drain edge".into());
        }
        let args = plan.arguments();
        if id == edge.target_launch() {
            let (CallTarget::Builtin("Task.Launch"), [reference, _, gate]) = (plan.target, args)
            else {
                return Err("invalid external drain target".into());
            };
            if state.drain.is_some() || edge.target_gate() != gate.id {
                return Err("invalid drain gate or launch order".into());
            }
            let key = self
                .fn_key_of(reference)
                .ok_or("missing drain target worker")?;
            return self.emit_task_spawn(
                b,
                state,
                &key,
                &args[1..],
                None,
                TaskLaunch::DrainTarget {
                    ready_receive: edge.ready_receive(),
                },
            );
        }
        if id == edge.launch() {
            let Some(Pending::Root { next, .. }) = &mut state.drain else {
                return Err("missing nested drain root".into());
            };
            if *next != id {
                return Err("out-of-order nested drain launch".into());
            }
            *next = edge.receive();
            let permit = typed_scope::Launch::checked(self.program, source, plan)?;
            return self.emit_task_spawn(
                b,
                state,
                edge.scope_key(),
                &args[1..],
                None,
                TaskLaunch::Handoff(permit),
            );
        }
        if id == edge.parent_start() || id == edge.leaf_start() {
            let CallTarget::Function {
                module,
                name,
                is_extern: false,
            } = plan.target
            else {
                return Err("nested drain must start a direct function".into());
            };
            let key = format!("m{module}::{name}");
            let parent = id == edge.parent_start();
            if !matches!(state.drain.take(), Some(Pending::Start(expected)) if expected == id)
                || state.unit_delivery.is_some()
                || key
                    != (if parent {
                        edge.parent_key()
                    } else {
                        edge.leaf_key()
                    })
                || !self
                    .program
                    .async_start(id)
                    .is_some_and(|op| op.target == key && op.result == AsyncOutput::Unit)
            {
                return Err("nested drain start lacks its checked owner".into());
            }
            let child = self.emit_resume_target(b, state, &key, args, true, true)?;
            if !parent {
                state.drain = Some(Pending::Announce(edge.announce()));
            }
            return Ok(child);
        }

        let CallTarget::BuiltinMethod { name, receiver } = plan.target else {
            return Err("invalid nested drain channel operation".into());
        };
        if id == edge.announce() {
            if name != "TrySend"
                || args.len() != 1
                || !matches!(state.drain.take(), Some(Pending::Announce(expected)) if expected == id)
            {
                return Err("announcement before child registration".into());
            }
            let channel = self.expr(b, state, receiver)?;
            return self.channel_method(b, state, name, channel, args);
        }
        let Some(Pending::Root { gate, next }) = state.drain.take() else {
            return Err("missing nested drain receiver".into());
        };
        if name != "Receive"
            || !args.is_empty()
            || next != id
            || (id != edge.ready_receive() && id != edge.receive())
        {
            return Err("invalid nested drain receiver".into());
        }
        let channel = self.expr(b, state, receiver)?;
        let received = self.channel_method(b, state, name, channel, args)?;
        // The only legal message is 1. On a closed, empty receiver, keep
        // the source AssertEq and its first diagnostic; never manufacture
        // success, cancel the target, or sweep unrelated channels/tasks.
        let missing = b.ins().icmp_imm_s(IntCC::Equal, received, 0);
        let abort = b.create_block();
        let done = b.create_block();
        b.ins().brif(missing, abort, &[], done, &[]);
        b.switch_to_block(abort);
        self.call_runtime(b, self.runtime.channel_close, &[gate]);
        b.ins().jump(done, &[]);
        b.switch_to_block(done);
        if id == edge.ready_receive() {
            state.drain = Some(Pending::Root {
                gate,
                next: edge.launch(),
            });
        }
        Ok(received)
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
fn unit_drain_binds_callback_ready_pc_and_single_task_leaf() {
    use wang_core::ir::ResumeSlot::{Channel, Task};
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_scope_drain.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let main = &p.functions[&format!("m{}::main", p.entry)];
    let body = executable_body(p, main).unwrap().unwrap();
    let site = body
        .instructions
        .iter()
        .find_map(|op| match &op.op {
            Statement::Evaluate(e) if p.async_drain_site(e.id).is_some() => Some(e),
            _ => None,
        })
        .unwrap();
    let edge = p.async_drain_site(site.id).unwrap();
    assert_eq!(edge.launch(), site.id);
    let plan = compiler.call_plan(site).unwrap();
    let reference = &plan.arguments()[0];
    let permit = typed_scope::Launch::checked(p, site, plan).unwrap();
    assert!(typed_scope::Launch::checked(p, reference, plan).is_err());
    assert!(compiler.fn_key_of(reference).is_none());
    assert!(compiler
        .task_entry_thunk(edge.scope_key(), Some(&permit))
        .is_ok());
    for key in [edge.scope_key(), edge.parent_key(), edge.leaf_key()] {
        let id = compiler.funcs[key].0;
        assert_eq!(
            compiler.module.declarations().get_function_decl(id).linkage,
            Linkage::Local
        );
        assert!(compiler.task_thunk(key).is_err());
    }
    let scope = &p.functions[edge.scope_key()];
    let parent = &p.functions[edge.parent_key()];
    let leaf = &p.functions[edge.leaf_key()];
    assert!(
        matches!(Pending::entry(p, scope, None).unwrap(), Some(Pending::Start(id)) if id == edge.parent_start())
    );
    assert!(
        matches!(Pending::entry(p, parent, Some(Some(1))).unwrap(), Some(Pending::Start(id)) if id == edge.leaf_start())
    );
    assert!(Pending::entry(p, parent, None).unwrap().is_none());
    assert!(Pending::entry(p, parent, Some(None)).is_err());
    assert!(Pending::entry(p, parent, Some(Some(2))).is_err());
    assert!(Pending::entry(p, leaf, Some(Some(1))).unwrap().is_none());
    for (worker, slots, route) in [
        (parent, &[Task, Task, Channel][..], 0x30000 | (1_i64 << 41)),
        (leaf, &[Task][..], 0x10000 | (3_i64 << 41)),
    ] {
        let plan = p.continuation(&worker.key).unwrap();
        assert_eq!(plan.slots.as_slice(), slots);
        let word = compiler.checked_unit_targets(worker, plan).unwrap();
        assert_eq!(word, route | (1_i64 << 40));
        assert_eq!(
            typed_scope::child_marker(true, plan, word).unwrap(),
            word | (1_i64 << 44)
        );
        assert!(typed_scope::child_marker(true, plan, word ^ (1_i64 << 41)).is_err());
        let mut wrong = plan.clone();
        wrong.sites[0].task_slot = 1;
        assert!(compiler.checked_unit_targets(worker, &wrong).is_err());
    }
}
