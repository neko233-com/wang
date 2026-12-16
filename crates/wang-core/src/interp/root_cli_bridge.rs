//! One explicit non-watching CLI interpreter invocation. Never arm an
//! already loaded or caller-supplied VM.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::{CheckedProject, Diagnostic, Vm};
use crate::host::StdHost;

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use super::{root_eligibility::Eligibility, FnDef, PublicationPhase, RuntimeError, Value};
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use crate::scheduler::{
    ordinary_join_observation::JoinStats,
    ordinary_ownership::{CloseScope, DrainStatus, Ledger},
    SchedulerBinding,
};
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use std::time::Duration;

/// Cold load and execution have different existing CLI diagnostic paths.
#[doc(hidden)]
#[derive(Debug)]
pub enum FreshCliFailure {
    Load(Vec<Diagnostic>),
    Run(Vec<Diagnostic>),
}

// Do not derive the execution origin from the shape of a CheckedProject.
// ABI 2 rechecks bundled source and can produce an identical checked tree.
enum FreshCliInput {
    Source(crate::driver::FreshCliSource),
    Archive(crate::wanglib::LibPackage),
}

impl Vm<StdHost> {
    /// Dispatch a successful source build for a one-shot CLI invocation.
    #[doc(hidden)]
    pub fn run_fresh_cli_source(
        source: crate::driver::FreshCliSource, args: Vec<String>,
    ) -> Result<i32, FreshCliFailure> {
        Self::run_fresh_cli_input(FreshCliInput::Source(source), args)
    }

    /// Dispatch a reopened ABI 2 package under its installed capability ceiling.
    #[doc(hidden)]
    pub fn run_fresh_cli_archive(
        package: crate::wanglib::LibPackage, args: Vec<String>,
    ) -> Result<i32, FreshCliFailure> {
        Self::run_fresh_cli_input(FreshCliInput::Archive(package), args)
    }

    /// Accept only the packet sealed by the one-shot file opener. A
    /// caller-assembled LibPackage always takes the ordinary path instead.
    #[doc(hidden)]
    pub fn run_opened_cli_archive(
        packet: crate::wanglib::FreshCliArchive, args: Vec<String>,
    ) -> Result<i32, FreshCliFailure> {
        use crate::wanglib::Opened;
        match packet.into_opened() {
            Opened::Legacy(package) => Self::run_fresh_cli_archive(package, args),
            Opened::Cold(root) => {
                let (program, allowed) = root.into_parts();
                Self::run_typed_root(program, Some(allowed), args)
            }
        }
    }

    pub(crate) fn eligible_cold_root(program: &Arc<CheckedProject>) -> bool {
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        { super::typed_task::Grant::root(program).is_some() }
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { let _ = program; false }
    }

    fn run_typed_root(
        project: Arc<CheckedProject>, allowed: Option<BTreeSet<String>>, args: Vec<String>,
    ) -> Result<i32, FreshCliFailure> {
        let denied = || FreshCliFailure::Load(vec![Diagnostic::error_code(
            None, crate::Span::default(), "E_TYPED_TASK_EXECUTOR",
            "typed task requires an eligible fresh main",
        )]);
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            let grant = super::typed_task::Grant::root(&project).ok_or_else(denied)?;
            let mut vm = Vm::new(StdHost::with_args(args));
            vm.set_allowed_modules(allowed.as_ref());
            vm.typed_task = Some(grant);
            vm.load(project.clone(), false).map_err(FreshCliFailure::Load)?;
            let root = (FreshCli { vm, project: &project }).arm().map_err(|_| denied())?;
            root.invoke().finish(ROOT_ERROR_GRACE)
        }
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { let _ = (project, allowed, args); Err(denied()) }
    }

    fn run_fresh_cli_input(input: FreshCliInput, args: Vec<String>) -> Result<i32, FreshCliFailure> {
        // Select policy before load or any effect; never treat archive output
        // as the source route just because its reconstructed AST is the same.
        let (project, allowed) = match input {
            FreshCliInput::Source(source) => {
                let (project, allowed) = source.into_parts();
                #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                if project.uses_typed_tasks() {
                    return Self::run_typed_root(project, allowed, args);
                }
                (project, allowed)
            }
            FreshCliInput::Archive(package) => {
                let allowed = package.runtime_capability_ceiling();
                (package.program, allowed)
            }
        };
        Self::run_fresh_cli(project, allowed.as_ref(), args)
    }

    /// Compatibility entry for already checked projects with no dispatch origin.
    /// Does not take custody of a caller's VM, host, or scheduler.
    #[doc(hidden)]
    pub fn run_fresh_cli(
        project: Arc<CheckedProject>,
        allowed_modules: Option<&BTreeSet<String>>,
        args: Vec<String>,
    ) -> Result<i32, FreshCliFailure> {
        Self::run_fresh_cli_inner(
            project, allowed_modules, args,
            #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            None,
        )
    }

    fn run_fresh_cli_inner(
        project: Arc<CheckedProject>,
        allowed_modules: Option<&BTreeSet<String>>,
        args: Vec<String>,
        #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        join_witness: Option<&mut Option<Arc<Ledger>>>,
    ) -> Result<i32, FreshCliFailure> {
        let mut vm = load_fresh(&project, allowed_modules, args)?;
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            vm = match (FreshCli { vm, project: &project }).arm() {
                Ok(root) => {
                    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
                    let root = match join_witness {
                        Some(receipt) => root.with_join_witness(receipt),
                        None => root,
                    };
                    return root.invoke().finish(ROOT_ERROR_GRACE);
                }
                Err(fresh) => fresh.vm,
            };
        }
        // Ineligible remains an ordinary run on the very same loaded VM.
        vm.run().map_err(FreshCliFailure::Run)
    }
}

fn load_fresh(
    project: &Arc<CheckedProject>,
    allowed_modules: Option<&BTreeSet<String>>,
    args: Vec<String>,
) -> Result<Vm<StdHost>, FreshCliFailure> {
    let mut vm = Vm::new(StdHost::with_args(args));
    vm.set_allowed_modules(allowed_modules);
    // Do not substitute the owned archive host policy or rerun a loader on
    // fallback. Its first diagnostic and all original load effects win.
    vm.load(project.clone(), false).map_err(FreshCliFailure::Load)?;
    Ok(vm)
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
struct FreshCli<'p> {
    vm: Vm<StdHost>,
    project: &'p Arc<CheckedProject>,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl<'p> FreshCli<'p> {
    fn eligible(&self) -> Option<&'p FnDef> {
        if !Arc::ptr_eq(self.vm.project()?, self.project)
            || self.vm.scheduler.is_some()
            || self.vm.ordinary_owner.is_some()
            || self.vm.in_worker
            || self.vm.current_task.is_some()
            || self.vm.cancel_flag.is_some()
            || self.vm.call_depth != 0
            || self.vm.publication_phase != PublicationPhase::Idle
            || self.vm.reload_count != 0
            || Arc::strong_count(&self.vm.reload_slot) != 1
            || !self.vm.reload_slot.lock().is_ok_and(|pending| pending.is_none())
        {
            return None;
        }
        let project: &'p CheckedProject = self.project.as_ref();
        let entry = Vm::<StdHost>::run_entry(project).ok()?;
        // This includes all actual cold initializers: ordinary workers
        // replay them before receiving the ledger's worker authority.
        let proof = Eligibility::prove(project).ok()?;
        proof.matches(project, entry).then_some(entry)
    }

    fn arm(mut self) -> Result<Root<'p, &'p FnDef>, Self> {
        let Some(entry) = self.eligible() else { return Err(self); };
        let global_free = self.project.globals.is_empty();
        let join_stats = (global_free && std::env::var("WANG_JOIN_STATS").as_deref() == Ok("1"))
            .then(|| Arc::new(JoinStats::default()));
        let (close, authority) = Ledger::fresh_cli_scope(global_free, join_stats.clone());
        self.vm.ordinary_owner = Some(authority);
        Ok(Root { vm: self.vm, project: self.project.as_ref(), state: entry, close, join_stats })
    }
}

// Budget for the one private cooperative error drain, not a runtime
// deadline for main/host I/O or a proof of worker thread exit.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
const ROOT_ERROR_GRACE: Duration = Duration::from_secs(2);

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
struct Root<'p, State> {
    vm: Vm<StdHost>,
    project: &'p CheckedProject,
    state: State,
    close: CloseScope,
    join_stats: Option<Arc<JoinStats>>,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl<'p> Root<'p, &'p FnDef> {
    #[cfg(test)]
    fn with_join_witness(mut self, receipt: &mut Option<Arc<Ledger>>) -> Self {
        // Arm and load through the same gate as the stock CLI before adding
        // either observational fixture input. Do not enable Join from here.
        let owner = self.vm.ordinary_owner.as_ref().expect("fresh CLI root");
        *receipt = Some(owner.observe_fresh_join_fixture());
        let queue = crate::scheduler::OwnedScheduler::new(2, self.vm.fs_grants.clone());
        self.vm.scheduler = Some(crate::scheduler::SchedulerBinding::Owned(queue));
        self
    }

    fn invoke(mut self) -> Root<'p, Result<Value, RuntimeError>> {
        let outcome = self.vm.invoke_main(self.state, PublicationPhase::OneShotMain);
        let outcome = outcome.and_then(|value| {
            if self.vm.typed_task.take().is_some_and(|grant| !grant.consumed()) {
                return Err(RuntimeError::new(self.state.module, self.state.span,
                    "typed task missing final observation").with_code("E_TYPED_TASK_STATE"));
            }
            Ok(value)
        });
        self.vm.ordinary_owner = None;
        Root { vm: self.vm, project: self.project, state: outcome, close: self.close,
            join_stats: self.join_stats }
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl Root<'_, Result<Value, RuntimeError>> {
    fn finish(self, grace: Duration) -> Result<i32, FreshCliFailure> {
        self.finish_with_worker_joins(grace).0
    }

    fn finish_with_worker_joins(
        mut self, grace: Duration,
    ) -> (Result<i32, FreshCliFailure>, Option<(usize, usize)>) {
        match self.state {
            Ok(value) => {
                let code = self.vm.finish_main_success(value);
                // Successful main has waited for accepted work, not for the
                // OS workers themselves. Consume only this one-shot owner's
                // pool. The normal finish gate rechecks pending under the
                // submit lock and joins the actual (possibly grown) pool.
                // Never close an attached scheduler or cancel successful work.
                let joins = match self.vm.scheduler.take() {
                    Some(SchedulerBinding::Owned(owner)) => owner.finish(),
                    _ => None,
                };
                if let Some(stats) = self.join_stats {
                    stats.write_summary();
                }
                (Ok(code), joins)
            }
            Err(error) => {
                let original = error.diagnostic(self.project);
                let drained = self.close.on_error(original, grace);
                // Only the fresh CLI owns admission: main has exited, and
                // Quiet means all reservations, bodies, and wake tails retired.
                // Do not wait for work or claim reuse if the scope timed out.
                let joins = if drained.status == DrainStatus::Quiet {
                    match self.vm.scheduler.take() {
                        Some(SchedulerBinding::Owned(owner)) => owner.finish_already_quiet(),
                        _ => None,
                    }
                } else {
                    None
                };
                (Err(FreshCliFailure::Run(drained.diagnostics)), joins)
            }
        }
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests;
