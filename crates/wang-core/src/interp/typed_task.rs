//! A single direct lexical launch/await pair. Neither a Wang Value nor a
//! process-wide handle carries the observer. Worker VMs only get load access.
use super::*;
use crate::builtins::typed_result::{has_root_role, Observer, RootThread};
use crate::ir::TypedTaskKind;
use crate::scheduler::{OwnedScheduler, SchedulerBinding};
use std::time::Duration;


#[cfg(test)]
pub(super) struct DeadlineFixtureConfig {
    pub(super) observe_budget: Duration,
    pub(super) prove_armed: bool,
    pub(super) pin_retirement: bool,
}

#[cfg(test)]
pub(super) struct DeadlineFixture {
    pub(super) owner: Option<crate::scheduler::typed_deadline::Owner>,
    pub(super) probe: Option<crate::timer_queue::RetirementProbe>,
    pub(super) root: RootThread,
    config: DeadlineFixtureConfig,
}

enum Phase { Leaf, Ready, Pending(Observer), Consumed }

pub(super) struct Grant {
    program: Arc<CheckedProject>,
    sites: Option<(ExprId, ExprId, RootThread)>,
    phase: Phase,
    #[cfg(test)]
    deadline_fixture: Option<DeadlineFixture>,
}

impl Grant {
    pub(super) fn matches(&self, program: &Arc<CheckedProject>) -> bool {
        Arc::ptr_eq(&self.program, program)
    }

    pub(super) fn consumed(&self) -> bool { matches!(self.phase, Phase::Consumed) }

    pub(super) fn eligible_root(program: &Arc<CheckedProject>) -> bool {
        has_root_role() && Self::prove_root_sites(program).is_some()
    }

    pub(super) fn root(program: &Arc<CheckedProject>) -> Option<Self> {
        let (launch, await_site) = Self::prove_root_sites(program)?;
        let owner = RootThread::capture()?;
        Some(Self {
            program: program.clone(),
            sites: Some((launch, await_site, owner)),
            phase: Phase::Ready,
            #[cfg(test)]
            deadline_fixture: None,
        })
    }

    #[cfg(test)]
    pub(super) fn root_deadline_fixture(
        program: &Arc<CheckedProject>, config: DeadlineFixtureConfig,
    ) -> Option<Self> {
        let (launch, wait) = Self::prove_sites(program, true)?;
        let root = RootThread::capture()?;
        Some(Self {
            program: program.clone(), sites: Some((launch, wait, root)), phase: Phase::Ready,
            deadline_fixture: Some(DeadlineFixture { root, config, owner: None, probe: None }),
        })
    }

    #[cfg(test)]
    pub(super) fn is_deadline_fixture(&self) -> bool { self.deadline_fixture.is_some() }

    #[cfg(test)]
    pub(super) fn take_deadline_fixture(&mut self) -> Option<DeadlineFixture> {
        self.deadline_fixture.take()
    }

    fn prove_root_sites(program: &Arc<CheckedProject>) -> Option<(ExprId, ExprId)> {
        Self::prove_sites(program, #[cfg(test)] false)
    }

    fn prove_sites(
        program: &Arc<CheckedProject>, #[cfg(test)] deadline_fixture: bool,
    ) -> Option<(ExprId, ExprId)> {
        if !program.globals.is_empty() { return None; }
        let entry = program.functions.get(&program.main_key()?)?;
        #[cfg(test)]
        let eligibility = if deadline_fixture {
            root_eligibility::Eligibility::prove_deadline_fixture(program)
        } else {
            root_eligibility::Eligibility::prove(program)
        };
        #[cfg(not(test))]
        let eligibility = root_eligibility::Eligibility::prove(program);
        if !eligibility.ok()?.matches(program, entry) {
            return None;
        }
        // Rebind both records against the actual executable before allowing
        // any initializers, main effects, argument evaluation or reservation.
        let mut launch = None;
        let mut sites = None;
        for instruction in executable_body(program, entry).ok()??.executable_prefix() {
            let Statement::Bind { name, init } = &instruction.op else { continue; };
            if let Some(plan) = program.typed_task_launch(init) {
                if launch.is_some() || plan.owner_entry != entry.key || plan.site != init.id
                    || !matches!(plan.result, TypedTaskKind::Int32) { return None; }
                let worker = program.functions.get(&plan.worker)?;
                let valid_worker = crate::ir::typed_task_leaf(program, worker, plan.result);
                #[cfg(test)]
                let valid_worker = if deadline_fixture { plan.deadline_proof(program).is_some() } else { valid_worker };
                if worker.key != plan.worker || !valid_worker {
                    return None;
                }
                launch = Some((plan.site, name));
            }
            if let Some(plan) = program.typed_task_await(init) {
                let (site, local) = launch?;
                let ExprKind::Await(operand) = &init.kind else { return None; };
                if sites.is_some() || plan.owner_entry != entry.key || plan.launch != site
                    || plan.site != init.id || operand.id != plan.task_use
                    || !matches!(&operand.kind, ExprKind::Ident(id) if id == local)
                    || !matches!(plan.result, TypedTaskKind::Int32) { return None; }
                sites = Some((site, plan.site));
            }
        }
        sites
    }
}

impl Vm<crate::host::StdHost> {
    pub(crate) fn load_typed_leaf(&mut self, program: Arc<CheckedProject>) -> Result<(), ()> {
        if !self.in_worker || has_root_role() || self.current_task.is_none()
            || self.ordinary_owner.is_none() || !program.globals.is_empty()
            || !program.uses_typed_tasks() { return Err(()); }
        self.typed_task = Some(Grant {
            program: program.clone(), sites: None, phase: Phase::Leaf,
            #[cfg(test)]
            deadline_fixture: None,
        });
        self.load(program, false).map_err(|_| ())
    }
}

impl<H: Host> Vm<H> {
    pub(super) fn bind_typed_task(
        &mut self, module: usize, scopes: &mut Vec<HashMap<String, Value>>,
        name: &str, init: &Expr,
    ) -> Result<bool, RuntimeError> {
        let Some(grant) = &self.typed_task else { return Ok(false); };
        let Some((launch, observe, root_thread)) = grant.sites else { return Ok(false); };
        if init.id != launch && init.id != observe { return Ok(false); }
        let fail = |code: &'static str| RuntimeError::new(module, init.span,
            format!("typed task binding failed: {code}")).with_code(code);
        let state = || fail("E_TYPED_TASK_STATE");
        let admission = || fail("E_TYPED_TASK_ADMISSION");
        let program = self.project.clone().ok_or_else(state)?;
        if !grant.matches(&program) || module != program.entry || self.call_depth != 1
            || self.publication_phase != PublicationPhase::OneShotMain || !root_thread.is_current()
            || self.in_worker || self.current_task.is_some() || self.cancel_flag.is_some()
            || !self.ordinary_owner.as_ref().is_some_and(|o| o.is_fresh_global_free_entry())
        { return Err(fail("E_TYPED_TASK_OWNER")); }
        if init.id == launch {
            if !matches!(grant.phase, Phase::Ready) || self.scheduler.is_some() {
                return Err(state());
            }
            let plan = program.typed_task_launch(init).ok_or_else(state)?;
            let worker = program.functions.get(&plan.worker).ok_or_else(state)?;
            let ExprKind::Call { args, .. } = &init.kind else { return Err(state()); };
            let [_, capture] = args.as_slice() else { return Err(state()); };
            if plan.capture != capture.id { return Err(state()); }
            self.require_committed_effect(PublicationEffect::Worker, module, init.span)?;
            let Value::Int(n) = self.eval(module, scopes, capture)? else { return Err(state()); };
            let n = i32::try_from(n).map_err(|_| state())?;
            let reservation = self.ordinary_owner.as_ref().and_then(|o| o.reserve()).ok_or_else(admission)?;
            // One finite leaf, no helper/parking jobs or CPU-count fanout.
            let pool = OwnedScheduler::new(1, self.fs_grants.clone());
            self.scheduler = Some(SchedulerBinding::Owned(pool));
            let queue = self.scheduler.as_ref().ok_or_else(state)?.queue();
            #[cfg(test)]
            if let Some(fixture) = self.typed_task.as_mut().ok_or_else(state)?.deadline_fixture.as_mut() {
                // This exact authored plan supplies the same immutable scalar
                // to AfterMs and the result; no arbitrary callbacks/delay input.
                if plan.deadline_proof(&program).is_none() {
                    return Err(state());
                }
                let owner = crate::scheduler::typed_deadline::Owner::new(root_thread, queue)
                    .ok_or_else(admission)?;
                fixture.probe = fixture.config.pin_retirement.then(|| owner.probe_fixture_retirement());
                fixture.owner = Some(owner); // Keep even on a rejected enqueue.
                let (observer, accepted) = fixture.owner.as_ref().ok_or_else(admission)?
                    .submit_checked_fixture(queue, n, reservation).ok_or_else(admission)?;
                if !accepted { return Err(admission()); }
                self.typed_task.as_mut().ok_or_else(state)?.phase = Phase::Pending(observer);
                return Ok(true);
            }
            let observer = queue.submit_typed(
                program.clone(), worker.module, worker.name.clone(), n, root_thread, reservation,
            ).ok_or_else(admission)?;
            self.typed_task.as_mut().ok_or_else(state)?.phase = Phase::Pending(observer);
        } else {
            let plan = program.typed_task_await(init).ok_or_else(state)?;
            if plan.launch != launch { return Err(state()); }
            let Some(SchedulerBinding::Owned(_)) = &self.scheduler else { return Err(state()); };
            let scheduler = self.scheduler.as_ref().ok_or_else(state)?.queue().identity();
            let grant = self.typed_task.as_mut().ok_or_else(state)?;
            let Phase::Pending(observer) = std::mem::replace(&mut grant.phase, Phase::Consumed)
                else { return Err(state()); };
            #[cfg(test)]
            let observed = if let Some(fixture) = &grant.deadline_fixture {
                let owner = fixture.owner.as_ref().ok_or_else(state)?;
                if fixture.config.prove_armed {
                    let queue = self.scheduler.as_ref().ok_or_else(state)?.queue();
                    if !owner.probe_after_arm(queue, Duration::from_secs(5)) {
                        return Err(state());
                    }
                }
                observer.wait_deadline_fixture(scheduler, fixture.config.observe_budget)
            } else {
                observer.wait(scheduler, Duration::from_secs(2))
            };
            #[cfg(not(test))]
            let observed = observer.wait(scheduler, Duration::from_secs(2));
            let n = observed.map_err(fail)?;
            scopes.last_mut().ok_or_else(state)?.insert(name.to_owned(), Value::Int(i64::from(n)));
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{driver::build_fresh_cli_source, host::StdHost, manifest::Project};

    #[test]
    fn typed_source_root_runs_real_leaf_and_rejects_reopened_arc() {
        for (case, (n, expr, expected, fail)) in [
            (i32::MIN, "n", i32::MIN, false),
            (i32::MAX, "n", i32::MAX, false),
            (i32::MIN, "-1 - n", i32::MAX, false),
            (i32::MAX, "-1 - n", i32::MIN, false),
            (i32::MAX, "n + 1", i32::MIN, false),
            (i32::MIN, "-n", i32::MIN, false),
            (i32::MAX, "((n + 1) * 3) - 4", 2147483644, false),
            (7, "2147483647 + 1", i32::MIN, false),
            (7, "(n * 0) + -(2 + 3)", -5, false),
            (7, "-1 - n", 0, true),
        ].into_iter().enumerate() {
            let check = if fail { "Assert(false);" } else { "" };
            let text = format!(r#"
                async fn echo(n: int32) -> int32 {{ {check} return {expr}; }}
                fn main() -> int32 {{
                    let pending: Task<int32> = Task.Launch(echo, {n});
                    let result: int32 = await pending;
                    return result;
                }}
            "#);
            let path = std::env::temp_dir().join(format!("wang_typed_{}_{case}.wang", std::process::id()));
            let mut file = std::fs::File::create_new(&path).unwrap();
            std::io::Write::write_all(&mut file, text.as_bytes()).unwrap();
            drop(file);
            let project = Project::discover(&path).unwrap();
            let first = build_fresh_cli_source(&project, None);
            let second = build_fresh_cli_source(&project, None);
            std::fs::remove_file(&path).unwrap();
            let (program, allowed) = first.unwrap().into_parts();
            assert!(program.uses_typed_tasks());
            let Err(FreshCliFailure::Load(errors)) =
                Vm::<StdHost>::run_fresh_cli(program, allowed.as_ref(), vec![])
                else { panic!("bare checked project received typed authority"); };
            assert_eq!(errors[0].code.as_deref(), Some("E_TYPED_TASK_EXECUTOR"));
            let outcome = Vm::<StdHost>::run_fresh_cli_source(second.unwrap(), vec![]);
            if fail {
                let Err(FreshCliFailure::Run(errors)) = outcome else { panic!("failed worker returned"); };
                assert_eq!(errors[0].code.as_deref(), Some("E_TYPED_TASK_FAILED"));
            } else {
                assert_eq!(outcome.unwrap(), expected);
            }
        }
    }
}
