//! Opt-in, serial VM service replacement for caller-trusted source bytes.
//!
//! Source intake is closed over the supplied files. This does not authenticate
//! the author or sandbox installed service calls. No archive, watch slot,
//! user-supplied checked program or native function address crosses this API.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Weak};

use super::{Host, ReloadPolicy, Vm};
use crate::checker::CheckedProject;
use crate::source::{Diagnostic, Span};
use crate::Type;

mod request;
mod scalar;
mod snapshot;
mod worker;

#[derive(Clone, Copy)]
enum Intake {
    Trusted,
    PreviewWorker,
    RequestService,
}

pub use request::{
    ConfigSlot, ConfiguredRequestService, PreparedConfiguredRequest, PreparedRequestSource,
    RequestRetirement, VerifiedRequest, VerifiedRequestService,
};
pub use scalar::Scalar;
pub use snapshot::TrustedSnapshot;

fn error(code: &str, message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic::error_code(None, Span::default(), code, message)]
}

/// Informational only. The same bytes can be installed twice or by different
/// sessions. Neither the digest nor this session-local sequence authorizes commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generation {
    pub number: u64,
    pub revision: [u8; 32],
}

struct Service {
    module: usize,
    name: String,
    params: Vec<Type>,
    result: Type,
}

struct Index {
    package: String,
    entry: String,
    services: BTreeMap<String, Service>,
    hot: BTreeMap<(String, String), (Type, bool)>,
}

impl Index {
    fn accepts(&self, next: &Self) -> Result<(), Vec<Diagnostic>> {
        if self.package != next.package || self.entry != next.entry {
            return Err(error("E_SESSION_IDENTITY", "package identity or entry changed"));
        }
        for (id, service) in &self.services {
            let Some(replacement) = next.services.get(id) else {
                return Err(error("E_SESSION_EXPORT", format!("missing service {id}")));
            };
            if service.params != replacement.params || service.result != replacement.result {
                return Err(error("E_SESSION_EXPORT", format!("signature changed for {id}")));
            }
        }
        for (key, shape) in &self.hot {
            if next.hot.get(key) != Some(shape) {
                return Err(error(
                    "E_SESSION_STATE",
                    format!("missing or incompatible hot slot {}::{}", key.0, key.1),
                ));
            }
        }
        Ok(())
    }
}

struct Candidate {
    program: Arc<CheckedProject>,
    allowed: Option<BTreeSet<String>>,
    revision: [u8; 32],
    index: Index,
}

/// A one-use proposal. Dropping it abandons the candidate without running it.
/// Only weak witnesses refer to the installed session and its base program.
pub struct PreparedSource {
    owner: Weak<()>,
    base: Weak<CheckedProject>,
    next: Candidate,
}

/// A single owner runs a call or installs a prepared generation, never both.
/// This interface has no background consumer or reentrant publication point.
pub struct VerifiedHotSession<H: Host> {
    owner: Arc<()>,
    vm: Vm<H>,
    generation: Generation,
    index: Index,
    intake: Intake,
}

impl<H: Host> VerifiedHotSession<H> {
    /// Check the supplied snapshot and install its first generation. A host
    /// belongs to the session; failed construction drops it with the VM.
    pub fn open(host: H, source: TrustedSnapshot) -> Result<Self, Vec<Diagnostic>> {
        Self::open_with(host, source, Intake::Trusted)
    }

    /// Install an owner-trusted scalar preview with the worker's closed
    /// checked subset. Unlike ordinary sessions, no module capability is
    /// available, even if the source manifest requests one.
    pub fn open_preview_worker(host: H, source: TrustedSnapshot) -> Result<Self, Vec<Diagnostic>> {
        Self::open_with(host, source, Intake::PreviewWorker)
    }

    fn open_with(host: H, source: TrustedSnapshot, intake: Intake) -> Result<Self, Vec<Diagnostic>> {
        let Candidate { program, allowed, revision, index } = source.check(intake)?;
        let mut vm = Vm::new(host);
        vm.load_with_policy(program, false, ReloadPolicy::Source(allowed))?;
        Ok(Self {
            owner: Arc::new(()),
            vm,
            generation: Generation { number: 1, revision },
            index,
            intake,
        })
    }

    pub fn generation(&self) -> Generation {
        self.generation
    }

    /// The current service IDs in durable, not module-number, order.
    pub fn symbols(&self) -> impl Iterator<Item = &str> {
        self.index.services.keys().map(String::as_str)
    }

    /// Compile exactly one new graph. No initialization, staged values, calls
    /// or notifications occur here. Calls may still update the current state.
    pub fn prepare(&self, source: TrustedSnapshot) -> Result<PreparedSource, Vec<Diagnostic>> {
        let next = source.check(self.intake)?;
        self.index.accepts(&next.index)?;
        let _ = ReloadPolicy::Source(next.allowed.clone()).preflight(&self.vm.allowed_modules)?;
        Ok(PreparedSource {
            owner: Arc::downgrade(&self.owner),
            base: Arc::downgrade(self.vm.project().expect("session is installed")),
            next,
        })
    }

    /// Consume one proposal at an idle boundary. Stale and foreign proposals
    /// cannot reach migration. State is read at commit, not at preparation.
    pub fn commit(&mut self, prepared: PreparedSource) -> Result<Generation, Vec<Diagnostic>> {
        if !prepared.owner.ptr_eq(&Arc::downgrade(&self.owner))
            || !prepared.base.ptr_eq(&Arc::downgrade(self.vm.project().expect("session is installed")))
        {
            return Err(error("E_SESSION_STALE", "foreign or superseded session proposal"));
        }
        let Candidate { program, allowed, revision, index } = prepared.next;
        let number = self.generation.number.checked_add(1)
            .ok_or_else(|| error("E_SESSION_GENERATION", "generation limit reached"))?;
        // The original policy, shape and staged VM checks remain the final
        // authority. No caller-visible state is updated on an error. After
        // successful installation only infallible metadata moves remain.
        self.vm.load_with_policy(program, true, ReloadPolicy::Source(allowed))?;
        self.index = index;
        self.generation = Generation { number, revision };
        Ok(self.generation)
    }

    /// Only the current generation's checked @WangSymbol functions are callable.
    /// Calls use ordinary VM semantics (including the existing worker drain).
    pub fn call(
        &mut self,
        id: &str,
        args: Vec<Scalar>,
    ) -> Result<Option<Scalar>, Vec<Diagnostic>> {
        let service = self.index.services.get(id)
            .ok_or_else(|| error("E_SESSION_EXPORT", "unknown service id"))?;
        if args.len() != service.params.len() {
            return Err(error("E_SESSION_ARGUMENT", "wrong service argument count"));
        }
        let values = args.into_iter().zip(&service.params)
            .map(|(arg, ty)| arg.input(ty))
            .collect::<Result<Vec<_>, _>>()?;
        let value = self.vm.run_function(service.module, &service.name, values)?;
        Scalar::output(value, &service.result)
    }
}

#[cfg(test)]
mod tests;
