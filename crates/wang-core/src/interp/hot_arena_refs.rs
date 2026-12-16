//! A retained weak ArenaRef may not outlive or reinterpret its original frame.
use std::{cell::RefCell, collections::HashSet, rc::Rc};

use crate::{
    types::{FloatTy, Type},
    value::{ArenaBox, ArenaRefInner, Value},
};

use super::hot_snapshot;

#[derive(Default)]
pub(super) struct Owners(HashSet<*const RefCell<ArenaBox>>);

impl Owners {
    /// Only direct hot Arena roots paired across both checked generations
    /// are admitted. Keep identity, not another strong reference.
    pub(super) fn note(&mut self, value: &Value) {
        if let Value::Arena(owner) = value {
            self.0.insert(Rc::as_ptr(owner));
        }
    }

    pub(super) fn validate_slot(
        &self, prior: &Type, candidate: &Type, slot: &ArenaRefInner, path: &str,
    ) -> Result<(), String> {
        let incompatible = || format!(
            "`{path}`: incompatible hot arena slot type: {prior} -> {candidate}; load cold",
        );
        let (Type::ArenaRef(old), Type::ArenaRef(next)) = (prior, candidate) else {
            return Err(incompatible());
        };
        // Only exact scalar contracts are proven. Nominal classes, enums,
        // erased payloads and aggregates need an independent migration proof.
        if old != next || !matches!(next.as_ref(), Type::Bool | Type::Str | Type::Int(_)
            | Type::UInt(_) | Type::Float(_))
        {
            return Err(incompatible());
        }
        let frame = slot.arena.upgrade()
            .ok_or_else(|| format!("`{path}`: hot arena slot's original frame expired"))?;
        if !self.0.contains(&Rc::as_ptr(&frame)) {
            return Err(format!("`{path}`: hot arena slot requires its original direct hot Arena owner"));
        }
        let frame = hot_snapshot::read(&frame, path)?;
        if !frame.alive.get() {
            return Err(format!("`{path}`: hot arena slot's original frame already ended"));
        }
        let slots = hot_snapshot::read(&frame.slots, path)?;
        let value = slots.get(slot.index)
            .ok_or_else(|| format!("`{path}`: hot arena slot no longer exists in its original frame"))?;
        let valid = match (next.as_ref(), value) {
            (Type::Bool, Value::Bool(_)) | (Type::Str, Value::Str(_))
            | (Type::Float(FloatTy::F64), Value::Float(_)) => true,
            (Type::Int(kind), Value::Int(value)) => kind.wrap(*value) == *value,
            (Type::UInt(kind), Value::UInt(value)) => kind.wrap(*value) == *value,
            (Type::Float(FloatTy::F32), Value::Float(value)) =>
                f64::from(*value as f32).to_bits() == value.to_bits(),
            _ => false,
        };
        if !valid {
            return Err(format!("`{path}`: actual hot arena slot payload does not match {next}"));
        }
        Ok(())
    }
}
