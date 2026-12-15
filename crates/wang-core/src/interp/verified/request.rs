//! Immutable checked generation publication for explicitly owned Rust requests.
//! Unlike the serial session, a request has no persistent global state.
use std::sync::{Arc, Weak};

use super::{error, Candidate, Generation, Host, Intake, ReloadPolicy, Scalar, TrustedSnapshot, Vm};
use crate::checker::CheckedProject;
use crate::types::IntTy;
use crate::{Diagnostic, Type};

mod configured;
pub use configured::{ConfigSlot, ConfiguredRequestService, PreparedConfiguredRequest};

struct Published {
    generation: Generation,
    checked: Candidate,
}

impl Published {
    fn new(checked: Candidate, number: u64) -> Self {
        Self { generation: Generation { number, revision: checked.revision }, checked }
    }
}

/// Publication changes only future admissions. The caller owns this
/// publisher and any threads it uses to consume the separate request leases.
pub struct VerifiedRequestService {
    owner: Arc<()>,
    current: Arc<Published>,
}

/// Checked, one-use offer belonging to one exact installed generation.
/// Holding this value does not retain the prior checked graph.
pub struct PreparedRequestSource {
    owner: Weak<()>,
    base: Weak<Published>,
    next: Candidate,
}

/// Observes release of the actual old checked graph without retaining it.
/// This is not a handle to that graph, a wait API, or an unload witness.
pub struct RequestRetirement(Weak<CheckedProject>);

impl RequestRetirement {
    /// True when no strong owners of this checked graph remain.
    pub fn is_retired(&self) -> bool {
        self.0.strong_count() == 0
    }
}

/// One stable-symbol request. It can move to a caller-owned thread before
/// being consumed, but carries no VM, raw handle or runtime Value.
pub struct VerifiedRequest {
    selected: Arc<Published>,
    id: String,
    args: Vec<Scalar>,
}

impl VerifiedRequestService {
    /// Verify immutable caller-trusted source without executing Wang code.
    pub fn open(source: TrustedSnapshot) -> Result<Self, Vec<Diagnostic>> {
        Ok(Self {
            owner: Arc::new(()),
            current: Arc::new(Published::new(checked(source)?, 1)),
        })
    }

    pub fn generation(&self) -> Generation {
        self.current.generation
    }

    pub fn symbols(&self) -> impl Iterator<Item = &str> {
        self.current.checked.index.services.keys().map(String::as_str)
    }

    /// Carry out bounded-input, in-memory checking. Neither caller clock
    /// nor a Wang service can run during preparation.
    pub fn prepare(&self, source: TrustedSnapshot) -> Result<PreparedRequestSource, Vec<Diagnostic>> {
        let next = checked(source)?;
        self.current.checked.index.accepts(&next.index)?;
        ReloadPolicy::Source(next.allowed.clone()).preflight(&self.current.checked.allowed)?;
        Ok(PreparedRequestSource {
            owner: Arc::downgrade(&self.owner),
            base: Arc::downgrade(&self.current),
            next,
        })
    }

    /// Publish a compatible graph for future requests only. A foreign or
    /// stale offer cannot change the current graph, even with identical bytes.
    pub fn commit(
        &mut self,
        offer: PreparedRequestSource,
    ) -> Result<(Generation, RequestRetirement), Vec<Diagnostic>> {
        if !offer.owner.ptr_eq(&Arc::downgrade(&self.owner))
            || !offer.base.ptr_eq(&Arc::downgrade(&self.current))
        {
            return Err(error("E_SESSION_STALE", "foreign or superseded request source offer"));
        }
        let number = self.current.generation.number.checked_add(1)
            .ok_or_else(|| error("E_SESSION_GENERATION", "generation limit reached"))?;
        let retired = RequestRetirement(Arc::downgrade(&self.current.checked.program));
        self.current = Arc::new(Published::new(offer.next, number));
        Ok((self.current.generation, retired))
    }

    /// Resolve and pin one exact stable ID and its scalar arguments.
    pub fn begin(&self, id: &str, args: Vec<Scalar>) -> Result<VerifiedRequest, Vec<Diagnostic>> {
        let (id, def) = self.current.checked.index.services.get_key_value(id)
            .ok_or_else(|| error("E_SESSION_EXPORT", "unknown service id"))?;
        if args.len() != def.params.len() || !def.params.iter().zip(&args).all(|(ty, value)| {
            matches!((ty, value),
                (Type::Bool, Scalar::Bool(_)) | (Type::Int(IntTy::I64), Scalar::I64(_)))
        }) {
            return Err(error("E_SESSION_ARGUMENT", "request argument signature mismatch"));
        }
        Ok(VerifiedRequest { selected: self.current.clone(), id: id.clone(), args })
    }
}

fn checked(source: TrustedSnapshot) -> Result<Candidate, Vec<Diagnostic>> {
    let candidate = source.check(Intake::RequestService)?;
    // Reuse the VM's final policy/shape preflight on a fresh, idle owner.
    // No installed VM or globals are retained, no service or clock invoked.
    Vm::new(RequestHost(|| 0)).prepare_globals(
        &candidate.program, false, &ReloadPolicy::Source(candidate.allowed.clone()),
    )?;
    Ok(candidate)
}

impl VerifiedRequest {
    /// Consumes this lease. The VM is created, used and dropped on this
    /// thread. The explicitly supplied virtual clock is the sole allowed
    /// Wang-to-Rust call; it is not a promise to preempt Rust or Wang code.
    pub fn run(
        self,
        virtual_clock: impl FnMut() -> i64,
    ) -> Result<(Generation, Option<Scalar>), Vec<Diagnostic>> {
        let Self { selected, id, args } = self;
        let checked = &selected.checked;
        let service = &checked.index.services[&id];
        let values = args.into_iter().zip(&service.params)
            .map(|(arg, ty)| arg.input(ty))
            .collect::<Result<Vec<_>, _>>()?;
        let output = {
            let mut vm = Vm::new(RequestHost(virtual_clock));
            vm.load_with_policy(checked.program.clone(), false, ReloadPolicy::Source(checked.allowed.clone()))?;
            let result = vm.run_function(service.module, &service.name, values)?;
            Scalar::output(result, &service.result)?
        };
        // The local VM and its project reference went away before retirement.
        Ok((selected.generation, output))
    }
}

/// No StdHost or ambient Host defaults for arguments, env, console or sleep.
struct RequestHost<C>(C);

impl<C: FnMut() -> i64> Host for RequestHost<C> {
    fn now_ms(&mut self) -> i64 { (self.0)() }
    fn print(&mut self, _: &str) {}
    fn eprint(&mut self, _: &str) {}
    fn read_line(&mut self) -> Option<String> { None }
    fn args(&self) -> Vec<String> { Vec::new() }
    fn env(&self, _: &str) -> Option<String> { None }
    fn sleep_ms(&mut self, _: u64) {}
}
