//! Private finite protected App entry. This is the normal checked Wang
//! frame behind the existing durable owner, never an ordinary VM entry,
//! a host callback API, a native role, or a default activation provider.

use super::*;
use crate::{
    ast::{AssignOp, BinOp, Expr, ExprKind, Stmt},
    checker::{GlobalDef, Res},
    host::BufferHost,
    interp::PublicationPhase,
    ir::{Place, Statement, Update},
    types::{IntTy, Type},
    Value,
};

pub(super) const MAX_WIRE: usize = 16 * 1024;
const INT32: Type = Type::Int(IntTy::I32);

fn refused() -> Failure {
    Failure::Vm(LoadFailure::Preflight(vec![Diagnostic::error_code(None, Span::default(),
        "E_PROTECTED_FINITE_ENTRY",
        "expected one ordinary checked Int32 main updating and returning its only hot slot",
    )]))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryContract { Main, SignedFrames }

impl EntryContract {
    fn refused(self) -> Failure {
        match self {
            Self::Main => refused(),
            Self::SignedFrames => Failure::Vm(LoadFailure::Preflight(vec![
                Diagnostic::error_code(None, Span::default(), "E_PROTECTED_SIGNED_FRAME",
                    "expected matching capability-free Int32 main and frame over the same retained hot slot"),
            ])),
        }
    }
}

pub(super) enum FrameCall { Boot, Frame }

#[derive(PartialEq, Eq)]
struct SlotIdentity {
    module: String,
    key: String,
    name: String,
}

struct Proof {
    project: Arc<CheckedProject>,
    slot: SlotIdentity,
    contract: EntryContract,
    frame_key: Option<String>,
}

fn reads_slot(project: &CheckedProject, expr: &Expr, global: &GlobalDef) -> bool {
    matches!(&expr.kind, ExprKind::Ident(name) if name == &global.name)
        && project.types.get(expr.id as usize) == Some(&INT32)
        && matches!(project.resolutions.get(expr.id as usize),
            Some(Res::Global { module, name }) if *module == global.module && name == &global.name)
}

fn int_literal(project: &CheckedProject, expr: &Expr) -> Option<i32> {
    if project.types.get(expr.id as usize) != Some(&INT32)
        || !matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
    {
        return None;
    }
    let ExprKind::Int(value) = &expr.kind else { return None };
    i32::try_from(*value).ok()
}

impl Proof {
    fn check(app: &CheckedApp) -> Result<Self, Failure> {
        Self::check_contract(app, EntryContract::Main)
    }

    fn check_contract(app: &CheckedApp, contract: EntryContract) -> Result<Self, Failure> {
        let refused = || contract.refused();
        let project = &app.program;
        let function_count = if contract == EntryContract::Main { 1 } else { 2 };
        if !app.ceiling.is_empty() || project.is_hosted_source_only() || project.uses_typed_tasks()
            || !project.fallible_task_functions.is_empty() || project.modules.len() != 1
            || project.functions.len() != function_count || project.globals.len() != 1
            || !project.structs.is_empty() || !project.interfaces.is_empty() || !project.enums.is_empty()
        {
            return Err(refused());
        }
        let module = project.modules.get(project.entry).ok_or_else(refused)?;
        if module.is_dep || !module.package_imports.is_empty() {
            return Err(refused());
        }
        let global = project.globals.values().next().ok_or_else(refused)?;
        if global.module != project.entry || global.ty != INT32 || !global.mutable || !global.hot
            || !global.annotations.is_empty()
            || global.init.as_ref().and_then(|init| int_literal(project, init)).is_none()
        {
            return Err(refused());
        }
        let entry = Vm::<BufferHost>::run_entry(project).map_err(|_| refused())?;
        Self::check_entry(project, entry, "main", global, contract)?;
        let frame_key = if contract == EntryContract::SignedFrames {
            let key = format!("m{}::frame", project.entry);
            let frame = project.functions.get(&key).filter(|frame| frame.key == key)
                .ok_or_else(refused)?;
            Self::check_entry(project, frame, "frame", global, contract)?;
            Some(key)
        } else {
            None
        };
        Ok(Self {
            project: Arc::clone(project),
            slot: SlotIdentity { module: module.path.clone(), key: global.key.clone(), name: global.name.clone() },
            contract,
            frame_key,
        })
    }

    fn check_entry(
        project: &CheckedProject, entry: &crate::checker::FnDef, name: &str,
        global: &GlobalDef, contract: EntryContract,
    ) -> Result<(), Failure> {
        let refused = || contract.refused();
        if entry.module != project.entry || entry.name != name || !entry.params.is_empty()
            || entry.ret != INT32 || entry.is_extern || entry.is_async || entry.dll.is_some()
            || !entry.annotations.is_empty() || !entry.type_params.is_empty() || entry.generic_instance.is_some()
        {
            return Err(refused());
        }
        // No loops, calls, dynamic operands, alternate branches, host or
        // scheduler effects. Match the original checked source and the
        // executable stores the real VM will use, not a second evaluator.
        let source = &entry.body.as_ref().ok_or_else(refused)?.stmts;
        let [Stmt::Assign { target, op: AssignOp::Add, value, .. },
             Stmt::Return { value: Some(returned), .. }] = source.as_slice() else { return Err(refused()); };
        let body = crate::ir::executable_body(project, entry).map_err(|_| refused())?.ok_or_else(refused)?;
        let [write, result] = body.executable_prefix() else { return Err(refused()); };
        let (Statement::Assign(store), Statement::Return(Some(actual_return))) = (&write.op, &result.op)
            else { return Err(refused()); };
        if write.ordinary_await.is_some() || write.ordinary_await_call.is_some() || write.ordinary_await_condition.is_some()
            || result.ordinary_await.is_some() || result.ordinary_await_call.is_some() || result.ordinary_await_condition.is_some()
            || store.target.id != target.id || store.rhs.id != value.id || actual_return.id != returned.id
            || store.ty != INT32 || store.update != Update::Compound(BinOp::Add)
            || !matches!(store.destination(), Place::Global { module, name }
                if module == global.module && name == global.name.as_str())
            || !reads_slot(project, target, global) || !reads_slot(project, &store.target, global)
            || !reads_slot(project, returned, global) || !reads_slot(project, actual_return, global)
        {
            return Err(refused());
        }
        let Some(step) = int_literal(project, value).filter(|step| (1..=16).contains(step))
            else { return Err(refused()); };
        if int_literal(project, &store.rhs) != Some(step) {
            return Err(refused());
        }
        Ok(())
    }
}

pub(super) fn check_release_candidate(app: &CheckedApp) -> bool {
    Proof::check(app).is_ok()
}

pub(super) fn check_signed_frame_release(app: &CheckedApp) -> bool {
    Proof::check_contract(app, EntryContract::SignedFrames).is_ok()
}

pub(super) struct StartParts(Vm<BufferHost>, Binding, Proof);

pub(super) struct FiniteApp<'config, F: OwnerFence> {
    // The VM is torn down before its containing durable owner drops its
    // sole-owner fence. No reader, VM, or provider handle escapes this type.
    owner: DurableIdle<'config, BufferHost, F>,
    proof: Proof,
    dispatched_sequence: Option<u64>,
}

impl<'config, F: OwnerFence> FiniteApp<'config, F> {
    #[cfg(test)]
    pub(super) fn fresh(
        protection: Protection<'config>, mut fence: F, wire: &[u8], expected_wire_sha256: [u8; 32],
    ) -> Result<Self, Failure> {
        let mut lease = fence.begin().map_err(|_| Failure::Unavailable)?;
        let parts = Self::prepare_start(
            &protection, &mut lease, TrustedStart::Fresh { wire, expected_wire_sha256 },
        )?;
        drop(lease);
        Self::from_started(protection, fence, parts)
    }

    pub(super) fn prepare_start(
        protection: &Protection<'config>, lease: &mut impl Lease, trusted: TrustedStart<'_>,
    ) -> Result<StartParts, Failure> {
        Self::prepare_contract_start(protection, lease, trusted, EntryContract::Main)
    }

    pub(super) fn prepare_signed_frames(
        protection: &Protection<'config>, lease: &mut impl Lease, trusted: TrustedStart<'_>,
    ) -> Result<StartParts, Failure> {
        Self::prepare_contract_start(protection, lease, trusted, EntryContract::SignedFrames)
    }

    fn prepare_contract_start(
        protection: &Protection<'config>, lease: &mut impl Lease, trusted: TrustedStart<'_>,
        contract: EntryContract,
    ) -> Result<StartParts, Failure> {
        if matches!(&trusted, TrustedStart::Fresh { wire, .. } if wire.is_empty() || wire.len() > MAX_WIRE) {
            return Err(contract.refused());
        }
        let (vm, active, proof) = DurableIdle::<'config, BufferHost, F>::start_proved_under(
            BufferHost::new(), protection, lease, trusted, |app| Proof::check_contract(app, contract),
        )?;
        Ok(StartParts(vm, active, proof))
    }

    pub(super) fn from_started(
        protection: Protection<'config>, fence: F, parts: StartParts,
    ) -> Result<Self, Failure> {
        let StartParts(vm, active, proof) = parts;
        let app = Self {
            owner: DurableIdle { vm, protection, active, fence },
            proof,
            dispatched_sequence: None,
        };
        if !app.current() { return Err(Failure::Unavailable); }
        Ok(app)
    }

    fn current(&self) -> bool {
        let vm = &self.owner.vm;
        !vm.activation_requires_idle_guard() && vm.publication_phase == PublicationPhase::Idle
            && vm.call_depth == 0 && !vm.in_worker && vm.scheduler.is_none()
            && vm.analysis.is_none() && vm.profiler.is_none() && vm.mocks.is_empty()
            && vm.owned_archive_stop.is_none() && vm.protected_release_order.is_none()
            && vm.current_task.is_none() && !vm.fallible_task && vm.cancel_flag.is_none()
            && vm.allowed_modules.as_ref().is_some_and(BTreeSet::is_empty)
            && vm.installed_archive_image == Some(self.owner.active.inner())
            && vm.protected_sequence == Some(self.owner.active.sequence())
            && vm.project().is_some_and(|project| Arc::ptr_eq(project, &self.proof.project))
            && Arc::strong_count(&vm.reload_slot) == 1 && Arc::weak_count(&vm.reload_slot) == 0
            && vm.reload_slot.try_lock().is_ok_and(|slot| slot.is_none())
    }

    fn require_current(&self) -> Result<(), Failure> {
        if self.current() { return Ok(()); }
        self.owner.vm.quarantine_activation();
        Err(Failure::Unavailable)
    }

    pub(super) fn binding(&self) -> Result<&Binding, Failure> {
        self.require_current()?;
        Ok(&self.owner.active)
    }

    pub(super) fn quarantined(&self) -> bool {
        self.owner.vm.activation_quarantined()
    }

    pub(super) fn activate(&mut self, wire: &[u8]) -> Result<Applied, Failure> {
        self.require_current()?;
        let contract = self.proof.contract;
        if wire.len() > MAX_WIRE { return Err(contract.refused()); }
        let slot = &self.proof.slot;
        let (applied, candidate) = self.owner.activate_proved(wire, |checked| {
            let candidate = Proof::check_contract(checked, contract)?;
            if &candidate.slot != slot { return Err(contract.refused()); }
            Ok(candidate)
        })?;
        // A higher sequence for identical code does not replace the VM
        // project. Keep the prior proof's original installed Arc in that case.
        if applied == Applied::Reloaded {
            self.proof = candidate;
        }
        self.require_current()?;
        Ok(applied)
    }

    pub(super) fn run_committed(&mut self) -> Result<i32, Failure> {
        self.require_current()?;
        let sequence = self.owner.active.sequence().get();
        if self.dispatched_sequence == Some(sequence) { return Err(Failure::Order); }
        // Observe the exact already-authenticated record under the same
        // owner fence, then release the short transaction before executing.
        // Immutability of referenced bytes belongs to that trusted provider.
        let expected = self.owner.active.slot();
        let still_committed = self.owner.fence.begin()
            .is_ok_and(|mut lease| lease.slot().is_ok_and(|current| current == expected));
        if !still_committed {
            self.owner.vm.quarantine_activation();
            return Err(Failure::Unavailable);
        }
        let entry = Vm::<BufferHost>::run_entry(&self.proof.project).map_err(|_| refused())?;
        self.dispatched_sequence = Some(sequence);
        self.owner.vm.owned_archive_cold_installed = false;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
            self.owner.vm.invoke_main(entry, PublicationPhase::OneShotMain)
        ));
        let value = match result {
            Ok(Ok(Value::Int(value))) if self.current() => i32::try_from(value).ok(),
            _ => None,
        };
        if let Some(value) = value { return Ok(value); }
        // A disturbed frame never authorizes a second execution or a new
        // release. This does not undo any already-authoritative store commit.
        self.owner.vm.quarantine_activation();
        Err(Failure::Unavailable)
    }

    pub(super) fn run_signed_frame(&mut self, call: FrameCall) -> Result<i32, Failure> {
        self.require_current()?;
        let contract = self.proof.contract;
        if contract != EntryContract::SignedFrames { return Err(contract.refused()); }
        let project = &self.proof.project;
        let entry = match call {
            FrameCall::Boot => Vm::<BufferHost>::run_entry(project).ok(),
            FrameCall::Frame => self.proof.frame_key.as_ref().and_then(|key| project.functions.get(key)),
        }.ok_or_else(|| contract.refused())?;
        let expected = self.owner.active.slot();
        let vm = &mut self.owner.vm;
        let fence = &mut self.owner.fence;
        let returned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // The independent owner and this actual short transaction pin the
            // exact enrolled slot through a proved call with no host effects,
            // callbacks, workers, loops or opportunity to dispatch an offer.
            let mut transaction = fence.begin().ok()?;
            if transaction.slot().ok()? != expected { return None; }
            vm.owned_archive_cold_installed = false;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
                vm.invoke_main(entry, PublicationPhase::OneShotMain)
            ));
            drop(transaction);
            Some(result)
        }));
        let value = match returned {
            Ok(Some(Ok(Ok(Value::Int(value))))) if self.current() => i32::try_from(value).ok(),
            _ => None,
        };
        if let Some(value) = value { return Ok(value); }
        // Never publish a result or dispatch a second operation from this
        // owner when the slot or proved call was disturbed.
        self.owner.vm.quarantine_activation();
        Err(Failure::Unavailable)
    }

    #[cfg(test)]
    pub(super) fn fixture_owner(&mut self) -> &mut DurableIdle<'config, BufferHost, F> {
        &mut self.owner
    }
}
