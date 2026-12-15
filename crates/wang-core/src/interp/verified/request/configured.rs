//! The request program never sees the separately checked record class.
//! Only explicitly mapped, owned scalar values enter an existing lease.
use super::{error, Generation, PreparedRequestSource, RequestRetirement, Scalar, TrustedSnapshot,
    VerifiedRequest, VerifiedRequestService};

use crate::checker::CheckedProject;
use crate::record::{self, ConfigScalar};
use crate::types::IntTy;
use crate::{Diagnostic, Type};
use std::collections::BTreeSet;
use std::sync::Arc;

const CONFIG_ERROR: &str = "E_SESSION_CONFIG";

/// Maps one zero-based checked parameter slot to one WNGR1 field ID.
#[derive(Clone, Copy)]
pub struct ConfigSlot {
    pub argument: usize,
    pub field_id: u32,
}

struct Config {
    project: Arc<CheckedProject>,
    package: String,
    entry: String,
    version: u32,
    values: Vec<Scalar>,
}

impl Config {
    fn read(
        source: TrustedSnapshot, record_id: &str, bytes: &[u8], slots: &[ConfigSlot], types: &[Type],
    ) -> Result<Self, Vec<Diagnostic>> {
        if bytes.len() > record::MAX_RECORD_BYTES {
            return Err(error(CONFIG_ERROR, "configuration exceeds the record byte limit"));
        }
        let (project, package, entry) = source.check_configuration_schema()?;
        let fields: Vec<_> = slots.iter().map(|s| s.field_id).collect();
        let (version, selected) = record::project_configuration(&project, record_id, bytes, &fields)
            .map_err(|message| error(CONFIG_ERROR, message))?;
        let mut values = Vec::with_capacity(slots.len());
        for (slot, value) in slots.iter().zip(selected) {
            values.push(match (&types[slot.argument], value) {
                (Type::Bool, ConfigScalar::Bool(value)) => Scalar::Bool(value),
                (Type::Int(IntTy::I64), ConfigScalar::I64(value)) => Scalar::I64(value),
                _ => return Err(error(CONFIG_ERROR, format!(
                    "record field {} does not match parameter slot {}", slot.field_id, slot.argument,
                ))),
            });
        }
        Ok(Self { project, package, entry, version, values })
    }

    fn accepts(&self, next: &Self, record_id: &str) -> Result<(), Vec<Diagnostic>> {
        if self.package != next.package || self.entry != next.entry {
            return Err(error(CONFIG_ERROR, "configuration package identity or entry changed"));
        }
        if self.version != next.version && self.version.checked_add(1) != Some(next.version) {
            return Err(error(CONFIG_ERROR, "configuration schema version must stay or advance by one"));
        }
        record::verify_read_compatibility(&self.project, &next.project, record_id)
            .map_err(|message| error(CONFIG_ERROR, message))
    }
}

/// One unpublished code-and-configuration pair. The underlying source offer
/// binds its authority to the same publisher and exact current code base.
pub struct PreparedConfiguredRequest {
    code: PreparedRequestSource,
    config: Config,
}

/// A Rust owner for one configured service. The configuration is immutable
/// once staged. Admission copies its scalars into each ordinary request.
pub struct ConfiguredRequestService {
    code: VerifiedRequestService,
    config: Config,
    record_id: String,
    symbol: String,
    slots: Vec<ConfigSlot>,
    arity: usize,
}

impl ConfiguredRequestService {
    /// Open one checked stable service and its separately checked record
    /// schema. The caller owns and trusts both immutable inputs.
    pub fn open(
        source: TrustedSnapshot,
        schema: TrustedSnapshot,
        record_id: &str,
        bytes: &[u8],
        mut slots: Vec<ConfigSlot>,
    ) -> Result<Self, Vec<Diagnostic>> {
        let code = VerifiedRequestService::open(source)?;
        let services = &code.current.checked.index.services;
        if services.len() != 1 {
            return Err(error(CONFIG_ERROR, "expected exactly one configured stable service"));
        }
        let (id, service) = services.first_key_value().expect("exactly one checked service");
        let symbol = id.clone();
        let types = &service.params;
        let arity = types.len();
        slots.sort_unstable_by_key(|s| s.argument);
        let mut ids = BTreeSet::new();
        if slots.is_empty() || slots.len() > arity
            || slots.windows(2).any(|pair| pair[0].argument == pair[1].argument)
            || slots.iter().any(|s| s.argument >= arity || s.field_id == 0 || !ids.insert(s.field_id))
        {
            return Err(error(CONFIG_ERROR, "expected nonempty, unique config slots and field IDs in range"));
        }
        let config = Config::read(schema, record_id, bytes, &slots, types)?;
        Ok(Self { code, config, record_id: record_id.into(), symbol, slots, arity })
    }

    pub fn generation(&self) -> Generation {
        self.code.generation()
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    /// Check both inputs and the fixed bindings without publishing or
    /// running service code, a clock, a record initializer or a migration.
    pub fn prepare(
        &self, source: TrustedSnapshot, schema: TrustedSnapshot, bytes: &[u8],
    ) -> Result<PreparedConfiguredRequest, Vec<Diagnostic>> {
        let code = self.code.prepare(source)?;
        let services = &code.next.index.services;
        if services.len() != 1 {
            return Err(error(CONFIG_ERROR, "expected exactly one configured stable service"));
        }
        // prepare() already checked the prior stable ID and full signature.
        let types = &services[&self.symbol].params;
        let config = Config::read(schema, &self.record_id, bytes, &self.slots, types)?;
        self.config.accepts(&config, &self.record_id)?;
        Ok(PreparedConfiguredRequest { code, config })
    }

    /// Publish for future admissions only. This exclusive owner never hands
    /// out the inner publisher. After its stale check succeeds, installation
    /// has no fallible step or callback between the two private assignments.
    pub fn commit(
        &mut self, proposal: PreparedConfiguredRequest,
    ) -> Result<(Generation, RequestRetirement), Vec<Diagnostic>> {
        let result = self.code.commit(proposal.code)?;
        self.config = proposal.config;
        Ok(result)
    }

    /// Enqueue nothing: select the current pair and take a copy of the
    /// bound values. Arguments cover the unbound slots in signature order.
    pub fn begin(&self, args: Vec<Scalar>) -> Result<VerifiedRequest, Vec<Diagnostic>> {
        if args.len() != self.arity - self.slots.len() {
            return Err(error("E_SESSION_ARGUMENT", "wrong number of unbound arguments"));
        }
        let mut args = args.into_iter();
        let mut bindings = self.slots.iter().zip(&self.config.values).peekable();
        let mut all = Vec::with_capacity(self.arity);
        for slot in 0..self.arity {
            let value = if bindings.peek().is_some_and(|(binding, _)| binding.argument == slot) {
                let (_, value) = bindings.next().expect("peeked binding");
                value.clone()
            } else {
                args.next().expect("checked unbound arity")
            };
            all.push(value);
        }
        self.code.begin(&self.symbol, all)
    }
}
