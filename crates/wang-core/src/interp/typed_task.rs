//! A single direct lexical launch/await pair. Neither a Wang Value nor a
//! process-wide handle carries the observer. Worker VMs only get load access.
use super::*;
use crate::builtins::typed_result::{has_root_role, Observer, RootThread};
use crate::ir::{CheckedTypedAwait, CheckedTypedHandoff, CheckedTypedLaunch, TypedTaskKind};
use crate::scheduler::{OwnedScheduler, OwnedTypedText, SchedulerBinding};
use std::time::{Duration, Instant};
use super::root_cli_bridge::checked_deadline::CloseOwner;


#[cfg(test)]
pub(super) struct DeadlineFixtureConfig {
    pub(super) observe_budget: Duration,
    pub(super) pre_bind_budget: Option<Duration>,
    pub(super) prove_armed: bool,
    pub(super) pin_retirement: bool,
}

pub(super) struct DeadlineRunState {
    pub(super) close: Option<CloseOwner>,
    pub(super) root: RootThread,
    observe_budget: Duration,
    #[cfg(test)]
    pub(super) probe: Option<crate::timer_queue::RetirementProbe>,
    #[cfg(test)]
    pub(super) pre_bind_active: Option<usize>,
    #[cfg(test)]
    pub(super) bound_int32: Option<i32>,
    #[cfg(test)]
    config: Option<DeadlineFixtureConfig>,
}

enum Phase { Leaf, Ready, Pending(Observer), Consumed }

#[derive(Clone, Copy, PartialEq, Eq)]
enum HelperPhase { Ready, Active, Spent }

#[cfg(test)]
thread_local! {
    static SCOPED_OFFERS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(super) fn with_scoped_offer_witness<T>(run: impl FnOnce() -> T) -> (T, usize) {
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) { SCOPED_OFFERS.with(|witness| witness.set(None)); }
    }
    SCOPED_OFFERS.with(|witness| {
        assert!(witness.get().is_none());
        witness.set(Some(0));
    });
    let _clear = Clear;
    let result = run();
    let offers = SCOPED_OFFERS.with(|witness| witness.get().expect("armed stock offer witness"));
    (result, offers)
}

struct Sites {
    launch: CheckedTypedLaunch,
    wait: CheckedTypedAwait,
    root: RootThread,
}

impl Sites {
    fn new(proved: &CheckedTypedHandoff<'_>, root: RootThread) -> Self {
        Self { launch: proved.launch().clone(), wait: proved.wait().clone(), root }
    }
}

pub(super) struct Grant {
    program: Arc<CheckedProject>,
    sites: Option<Sites>,
    next: Option<Sites>,
    serial: bool,
    second_scheduler: Option<u64>,
    helper: Option<HelperPhase>,
    phase: Phase,
    deadline: Option<DeadlineRunState>,
}

impl Grant {
    pub(super) fn matches(&self, program: &Arc<CheckedProject>) -> bool {
        Arc::ptr_eq(&self.program, program)
    }

    pub(super) fn consumed(&self) -> bool { matches!(self.phase, Phase::Consumed) }

    pub(super) fn has_wide_result(&self) -> bool {
        self.sites.as_ref().is_some_and(|sites| sites.wait.result.has_wide_result())
    }

    pub(super) fn has_stock_text(&self) -> bool {
        self.sites.as_ref().is_some_and(|sites| sites.launch.result == TypedTaskKind::TextCapture)
    }

    pub(super) fn is_serial(&self) -> bool { self.serial }

    fn root_serial(program: &Arc<CheckedProject>) -> Option<Self> {
        if !program.globals.is_empty() || !program.uses_serial_typed_pair() { return None; }
        let entry = program.functions.get(&program.main_key()?)?;
        if !root_eligibility::Eligibility::prove(program).ok()?.matches(program, entry) { return None; }
        let role = RootThread::capture()?;
        let mut pending = None;
        let mut pairs = Vec::new();
        for instruction in executable_body(program, entry).ok()??.executable_prefix() {
            let Statement::Bind { init, .. } = &instruction.op else { continue; };
            if program.typed_task_launch(init).is_some() {
                if pairs.len() == 2 || pending.replace(init).is_some() { return None; }
            } else if program.typed_task_await(init).is_some() {
                let handoff = CheckedTypedHandoff::checked(program, entry, pending.take()?, init)?;
                if !handoff.matches_generation(program)
                    || !crate::ir::typed_task_leaf(program, handoff.worker(), handoff.launch().result)
                { return None; }
                pairs.push(Sites::new(&handoff, role));
            }
        }
        if pending.is_some() || pairs.len() != 2 { return None; }
        let next = pairs.pop();
        Some(Self {
            program: program.clone(), sites: pairs.pop(), next, serial: true, second_scheduler: None, helper: None,
            phase: Phase::Ready, deadline: None,
        })
    }

    pub(super) fn is_helper(&self) -> bool { self.helper.is_some() }

    fn root_helper(program: &Arc<CheckedProject>) -> Option<Self> {
        let proof = crate::ir::CheckedTypedHelperCall::checked(program)?;
        let entry = program.functions.get(&program.main_key()?)?;
        if !root_eligibility::Eligibility::prove(program).ok()?.matches(program, entry) { return None; }
        let root = RootThread::capture()?;
        Some(Self {
            program: program.clone(), sites: Some(Sites::new(&proof.handoff, root)), next: None,
            serial: false, second_scheduler: None, helper: Some(HelperPhase::Ready),
            phase: Phase::Ready, deadline: None,
        })
    }

    pub(super) fn eligible_root(program: &Arc<CheckedProject>) -> bool {
        has_root_role() && Self::prove_root_sites(program)
            .is_some_and(|sites| sites.launch().result != TypedTaskKind::TextCapture)
    }

    pub(super) fn root(program: &Arc<CheckedProject>) -> Option<Self> {
        if program.uses_serial_typed_pair() { return Self::root_serial(program); }
        if program.typed_helper_key().is_some() { return Self::root_helper(program); }
        let proved = Self::prove_root_sites(program)?;
        let owner = RootThread::capture()?;
        Some(Self {
            program: program.clone(),
            sites: Some(Sites::new(&proved, owner)),
            next: None, serial: false, second_scheduler: None, helper: None,
            phase: Phase::Ready,
            deadline: None,
        })
    }

    #[cfg(test)]
    pub(super) fn root_deadline_fixture(
        program: &Arc<CheckedProject>, config: DeadlineFixtureConfig,
    ) -> Option<Self> {
        Self::root_deadline(program, config.observe_budget, Some(config))
    }

    pub(super) fn root_deadline(
        program: &Arc<CheckedProject>, observe_budget: Duration,
        #[cfg(test)] config: Option<DeadlineFixtureConfig>,
    ) -> Option<Self> {
        let proved = Self::prove_sites(program, true)?;
        Self::deadline_main(program, proved.launch().site, proved.wait().site)?;
        let root = RootThread::capture()?;
        Some(Self {
            program: program.clone(), sites: Some(Sites::new(&proved, root)),
            next: None, serial: false, second_scheduler: None, helper: None,
            phase: Phase::Ready,
            deadline: Some(DeadlineRunState {
                root, observe_budget, close: None,
                #[cfg(test)] config,
                #[cfg(test)] probe: None,
                #[cfg(test)] pre_bind_active: None,
                #[cfg(test)] bound_int32: None,
            }),
        })
    }

    // Admission can check the exact root without creating its concrete owner.
    pub(super) fn prove_deadline_root_sites(program: &Arc<CheckedProject>) -> Option<(ExprId, ExprId)> {
        let proved = Self::prove_sites(program, true)?;
        let (launch, wait) = (proved.launch().site, proved.wait().site);
        Self::deadline_main(program, launch, wait)?;
        Some((launch, wait))
    }

    fn deadline_main(program: &CheckedProject, launch: ExprId, wait: ExprId) -> Option<()> {
        let main = program.functions.get(&program.main_key()?)?;
        if main.is_async || main.is_extern || main.dll.is_some() || main.generic_instance.is_some()
            || !main.type_params.is_empty() || !main.params.is_empty() || !main.annotations.is_empty() {
            return None;
        }
        let [start, observed, suffix] = executable_body(program, main).ok()??.instructions.as_ref()
            else { return None };
        let Statement::Bind { init, .. } = &start.op else { return None };
        let Statement::Bind { name, init: await_init } = &observed.op else { return None };
        if launch != init.id || wait != await_init.id {
            return None;
        }
        let ExprKind::Call { args, .. } = &init.kind else { return None };
        let [_, capture] = args.as_slice() else { return None };
        let literal = matches!(&capture.kind, ExprKind::Int(_))
            || matches!(&capture.kind, ExprKind::Unary { op: crate::ast::UnOp::Neg, expr }
                if matches!(&expr.kind, ExprKind::Int(_)));
        if !literal { return None; }
        let local = |v: &Expr| {
            matches!(&v.kind, ExprKind::Ident(local) if local == name)
                && matches!(program.resolutions.get(v.id as usize), Some(Res::None))
                && program.types.get(v.id as usize) == Some(&TypedTaskKind::Int32.value_type())
        };
        match &suffix.op {
            // Preserve the older private result-return fixture.
            Statement::Return(Some(v)) if main.ret == TypedTaskKind::Int32.value_type() && local(v) => Some(()),
            Statement::Evaluate(expr) if main.ret == Type::Void => {
                let call = Call::lower(expr, program.resolutions.get(expr.id as usize)?)?;
                matches!((call.target, call.arguments()), (CallTarget::Builtin("Io.Println"), [v]) if local(v))
                    .then_some(())
            }
            _ => None,
        }
    }

    pub(super) fn deadline_mut(&mut self) -> Option<&mut DeadlineRunState> {
        self.deadline.as_mut()
    }

    pub(super) fn is_deadline(&self) -> bool { self.deadline.is_some() }

    pub(super) fn take_deadline(&mut self) -> Option<DeadlineRunState> {
        self.deadline.take()
    }

    fn prove_root_sites(program: &Arc<CheckedProject>) -> Option<CheckedTypedHandoff<'_>> {
        Self::prove_sites(program, false)
    }

    fn prove_sites(
        program: &Arc<CheckedProject>, deadline: bool,
    ) -> Option<CheckedTypedHandoff<'_>> {
        if !program.globals.is_empty() || program.uses_serial_typed_pair() || program.typed_helper_key().is_some() { return None; }
        let entry = program.functions.get(&program.main_key()?)?;
        let eligibility = if deadline {
            root_eligibility::Eligibility::prove_deadline(program)
        } else {
            root_eligibility::Eligibility::prove(program)
        };
        if !eligibility.ok()?.matches(program, entry) {
            return None;
        }
        // Rebind both records against the actual executable before allowing
        // any initializers, main effects, argument evaluation or reservation.
        let mut launch = None;
        let mut sites = None;
        for instruction in executable_body(program, entry).ok()??.executable_prefix() {
            let Statement::Bind { init, .. } = &instruction.op else { continue; };
            if program.typed_task_launch(init).is_some() && launch.replace(init).is_some() {
                return None;
            }
            if program.typed_task_await(init).is_some() {
                if sites.is_some() { return None; }
                let launch = launch?;
                sites = Some(if deadline {
                    CheckedTypedHandoff::checked(program, entry, launch, init)?
                } else {
                    CheckedTypedHandoff::checked_stock_root(program, entry, launch, init)?
                });
            }
        }
        let proved = sites?;
        let valid_worker = if deadline {
            proved.launch().deadline_proof(program).is_some()
        } else {
            crate::ir::typed_task_leaf(program, proved.worker(), proved.launch().result)
        };
        valid_worker.then_some(proved)
    }
}

impl Vm<crate::host::StdHost> {
    pub(crate) fn load_typed_leaf(&mut self, program: Arc<CheckedProject>) -> Result<(), ()> {
        if !self.in_worker || has_root_role() || self.current_task.is_none()
            || self.ordinary_owner.is_none() || !program.globals.is_empty()
            || !program.uses_typed_tasks() { return Err(()); }
        self.typed_task = Some(Grant {
            program: program.clone(), sites: None, next: None, serial: false, second_scheduler: None, helper: None, phase: Phase::Leaf,
            deadline: None,
        });
        self.load(program, false).map_err(|_| ())
    }
}

impl<H: Host> Vm<H> {
    pub(super) fn enter_stock_typed_helper(
        &mut self, call: &Expr, module: usize, name: &str, values: &[Value],
    ) -> Result<bool, RuntimeError> {
        let Some(grant) = &mut self.typed_task else { return Ok(false); };
        let Some(phase) = grant.helper else { return Ok(false); };
        let fail = || RuntimeError::new(module, call.span, "invalid stock typed helper call")
            .with_code("E_TYPED_TASK_OWNER");
        let project = self.project.as_ref().ok_or_else(fail)?;
        if phase != HelperPhase::Ready || !grant.matches(project) || self.call_depth != 1
            || self.publication_phase != PublicationPhase::OneShotMain || self.scheduler.is_some()
            || !grant.sites.as_ref().is_some_and(|sites| sites.root.is_current())
        { return Err(fail()); }
        let proof = crate::ir::CheckedTypedHelperCall::checked(project).ok_or_else(fail)?;
        if proof.call != call.id || proof.helper.module != module || proof.helper.name != name
            || !matches!(values, [Value::Int(bits)] if *bits == i64::from(proof.input))
        { return Err(fail()); }
        grant.helper = Some(HelperPhase::Active);
        Ok(true)
    }

    pub(super) fn leave_stock_typed_helper(&mut self) {
        if let Some(grant) = &mut self.typed_task {
            grant.helper = Some(HelperPhase::Spent);
        }
    }

    pub(super) fn bind_typed_task(
        &mut self, module: usize, scopes: &mut Vec<HashMap<String, Value>>,
        name: &str, init: &Expr,
    ) -> Result<bool, RuntimeError> {
        let Some(grant) = &self.typed_task else { return Ok(false); };
        let Some(sites) = &grant.sites else { return Ok(false); };
        let (launch, observe, root_thread) = (sites.launch.site, sites.wait.site, sites.root);
        let second_scheduler = grant.second_scheduler;
        if init.id != launch && init.id != observe { return Ok(false); }
        let fail = |code: &'static str| RuntimeError::new(module, init.span,
            format!("typed task binding failed: {code}")).with_code(code);
        let state = || fail("E_TYPED_TASK_STATE");
        let admission = || fail("E_TYPED_TASK_ADMISSION");
        let program = self.project.clone().ok_or_else(state)?;
        let correct_depth = match grant.helper {
            None => self.call_depth == 1,
            Some(HelperPhase::Active) => self.call_depth == 2,
            _ => false,
        };
        if !grant.matches(&program) || module != program.entry || !correct_depth
            || self.publication_phase != PublicationPhase::OneShotMain || !root_thread.is_current()
            || self.in_worker || self.current_task.is_some() || self.cancel_flag.is_some()
            || !self.ordinary_owner.as_ref().is_some_and(|o| o.is_fresh_global_free_entry())
        { return Err(fail("E_TYPED_TASK_OWNER")); }
        if init.id == launch {
            let valid_owner = match (second_scheduler, &self.scheduler) {
                (None, None) => true,
                (Some(id), Some(binding @ SchedulerBinding::Owned(_))) => binding.queue().identity() == id,
                _ => false,
            };
            if !matches!(grant.phase, Phase::Ready) || !valid_owner { return Err(state()); }
            let plan = program.typed_task_launch(init).filter(|plan| *plan == &sites.launch)
                .ok_or_else(state)?;
            if grant.deadline.is_some() && plan.deadline_proof(&program).is_none() {
                return Err(state());
            }
            let worker = program.functions.get(&plan.worker).ok_or_else(state)?;
            let ExprKind::Call { args, .. } = &init.kind else { return Err(state()); };
            let [_, capture] = args.as_slice() else { return Err(state()); };
            if plan.capture != capture.id { return Err(state()); }
            self.require_committed_effect(PublicationEffect::Worker, module, init.span)?;
            enum Offer { Integer(crate::ir::TypedTaskCapture), Text(OwnedTypedText) }
            let text_allowed = !grant.serial && grant.helper.is_none() && grant.deadline.is_none();
            let value = self.eval(module, scopes, capture)?;
            let capture = match (plan.result, value) {
                (TypedTaskKind::TextCapture, Value::Str(text)) if text_allowed => {
                    let owned = OwnedTypedText::copy_checked(&text)
                        .ok_or_else(|| fail("E_TYPED_TASK_CAPTURE_LENGTH"))?;
                    Offer::Text(owned)
                }
                (kind, Value::Int(n)) =>
                    Offer::Integer(crate::ir::TypedTaskCapture::checked(kind, n).ok_or_else(state)?),
                _ => return Err(state()),
            };
            let reservation = self.ordinary_owner.as_ref().and_then(|o| o.reserve()).ok_or_else(admission)?;
            // One finite leaf at a time. A reached second launch uses the
            // exact original owned pool, after its first body/packet retired.
            if second_scheduler.is_none() {
                let pool = OwnedScheduler::new(1, self.fs_grants.clone());
                self.scheduler = Some(SchedulerBinding::Owned(pool));
            }
            let queue = self.scheduler.as_ref().ok_or_else(state)?.queue();
            if let Some(fixture) = self.typed_task.as_mut().ok_or_else(state)?.deadline.as_mut() {
                // This exact authored plan supplies the same immutable scalar
                // to AfterMs and the result; no arbitrary callbacks/delay input.

                let owner = crate::scheduler::typed_deadline::Owner::new(root_thread, queue)
                    .ok_or_else(admission)?;
                #[cfg(test)]
                {
                    fixture.probe = fixture.config.as_ref().is_some_and(|test| test.pin_retirement)
                        .then(|| owner.probe_fixture_retirement());
                }
                let close = fixture.close.as_mut().ok_or_else(state)?;
                close.timer = Some(owner); // Keep even on a rejected enqueue.
                let Offer::Integer(crate::ir::TypedTaskCapture::Int32(n)) = capture else { return Err(state()); };
                let (observer, accepted) = close.timer.as_ref().ok_or_else(admission)?
                    .submit_checked(queue, n, reservation).ok_or_else(admission)?;
                if !accepted { return Err(admission()); }
                self.typed_task.as_mut().ok_or_else(state)?.phase = Phase::Pending(observer);
                return Ok(true);
            }
            use crate::builtins::typed_result::ResultWidth;
            let width = if plan.result.has_wide_result() { ResultWidth::I64 } else { ResultWidth::I32 };
            let observer = match capture {
                Offer::Integer(capture) => queue.submit_typed_width(
                    program.clone(), worker.module, worker.name.clone(), capture, root_thread, width, reservation),
                Offer::Text(capture) => queue.submit_typed_text(
                    program.clone(), worker.module, worker.name.clone(), capture, root_thread, reservation),
            }.ok_or_else(admission)?;
            let grant = self.typed_task.as_mut().ok_or_else(state)?;
            grant.phase = Phase::Pending(observer);
            #[cfg(test)]
            if grant.serial || grant.has_stock_text() {
                SCOPED_OFFERS.with(|witness| {
                    if let Some(n) = witness.get() { witness.set(Some(n + 1)); }
                });
            }
        } else {
            let wide = program.typed_task_await(init).filter(|plan| *plan == &sites.wait)
                .ok_or_else(state)?.result.has_wide_result();
            let Some(SchedulerBinding::Owned(_)) = &self.scheduler else { return Err(state()); };
            let scheduler = self.scheduler.as_ref().ok_or_else(state)?.queue().identity();
            let grant = self.typed_task.as_mut().ok_or_else(state)?;
            let Phase::Pending(observer) = std::mem::replace(&mut grant.phase, Phase::Consumed)
                else { return Err(state()); };
            if let Some(fixture) = &mut grant.deadline {
                let close = fixture.close.as_mut().ok_or_else(state)?;
                let owner = close.timer.as_ref().ok_or_else(state)?;
                #[cfg(test)]
                if fixture.config.as_ref().is_some_and(|test| test.prove_armed) {
                    let queue = self.scheduler.as_ref().ok_or_else(state)?.queue();
                    if !owner.probe_after_arm(queue, Duration::from_secs(5)) {
                        return Err(state());
                    }
                }
                let until = Instant::now().checked_add(fixture.observe_budget).ok_or_else(state)?;
                let n = observer.wait_checked_deadline_until(scheduler, until).map_err(fail)?;
                #[cfg(test)]
                if let Some(probe) = &fixture.probe {
                    // This is the existing reactor fence, after the real
                    // ready enqueue and before its active decrement.
                    let active = probe.terminal.recv_timeout(until.saturating_duration_since(Instant::now()))
                        .map_err(|_| state())?;
                    fixture.pre_bind_active = Some(active);
                }
                close.capture_pool(&mut self.scheduler).map_err(|debt| fail(debt.code()))?;
                #[cfg(test)]
                let until = match fixture.config.as_ref().and_then(|test| test.pre_bind_budget) {
                    Some(test_budget) => until.min(Instant::now().checked_add(test_budget).ok_or_else(state)?),
                    None => until,
                };
                close.confirm_before_bind(until).map_err(|debt| fail(debt.code()))?;
                // Retirement has closed the sole scope. The proved suffix
                // can only observe the exact int32; no new scheduling power.
                self.ordinary_owner = None;
                let locals = scopes.last_mut().ok_or_else(state)?;
                locals.insert(name.to_owned(), Value::Int(i64::from(n)));
                #[cfg(test)]
                {
                    fixture.bound_int32 = match locals.get(name) {
                        Some(Value::Int(bound)) => i32::try_from(*bound).ok(),
                        _ => None,
                    };
                }
                return Ok(true);
            }
            let budget = Duration::from_secs(2);
            let bits = if wide {
                observer.wait_retired_int64(scheduler, budget).map_err(fail)?
            } else {
                i64::from(observer.wait_retired(scheduler, budget).map_err(fail)?)
            };
            scopes.last_mut().ok_or_else(state)?.insert(name.to_owned(), Value::Int(bits));
            // Only a successful exact retired packet permits the next
            // pair. Timeout/cancel/failure return with Consumed and no offer.
            if let Some(next) = grant.next.take() {
                grant.sites = Some(next);
                grant.second_scheduler = Some(scheduler);
                grant.phase = Phase::Ready;
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{driver::build_fresh_cli_source, host::StdHost, manifest::Project};

    #[test]
    fn typed_source_signed_assertion_publishes_only_the_successful_result() {
        for (capture, expected) in [(i32::MAX, Some(i32::MIN)), (i32::MIN, None)] {
            let text = format!(r#"
                async fn echo(n: int32) -> int32 {{ Assert(n >= 0); return n + 1; }}
                fn main() -> int32 {{
                    let pending: Task<int32> = Task.Launch(echo, {capture});
                    let result: int32 = await pending;
                    return result;
                }}
            "#);
            let path = std::env::temp_dir().join(format!(
                "wang_typed_assertion_{}_{capture}.wang", std::process::id(),
            ));
            let mut file = std::fs::File::create_new(&path).unwrap();
            std::io::Write::write_all(&mut file, text.as_bytes()).unwrap();
            drop(file);
            let project = Project::discover(&path).unwrap();
            let checked = build_fresh_cli_source(&project, None);
            std::fs::remove_file(&path).unwrap();
            match (Vm::<StdHost>::run_fresh_cli_source(checked.unwrap(), vec![]), expected) {
                (Ok(actual), Some(expected)) => assert_eq!(actual, expected),
                (Err(FreshCliFailure::Run(errors)), None) => assert_eq!(
                    errors[0].code.as_deref(), Some("E_TYPED_TASK_FAILED"),
                ),
                _ => panic!("typed assertion did not respect the successful result edge"),
            }
        }
    }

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
