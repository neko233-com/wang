//! Exact witnesses for flat class keys that collapse after a field removal.
use crate::{checker::StructDef, types::Type, value::Value, CheckedProject};
use std::{collections::{hash_map::Entry, HashMap}, rc::Rc};

#[derive(PartialEq, Eq, Hash)]
enum Scalar {
    Bool(bool),
    Int(i64),
    UInt(u64),
    Str(Rc<str>),
}

pub(super) struct Collapse<'a> {
    old: &'a StructDef,
    new: &'a StructDef,
    first: HashMap<Vec<Scalar>, (Vec<Scalar>, usize)>,
}

impl<'a> Collapse<'a> {
    pub(super) fn for_removal(
        previous: &'a CheckedProject, next: &'a CheckedProject, from: &Type, to: &Type,
    ) -> Option<Self> {
        let (Type::Struct(old_key), Type::Struct(new_key)) = (from, to) else { return None };
        let old = previous.structs.get(old_key)?;
        let new = next.structs.get(new_key)?;
        if old.fields.len() <= new.fields.len() || old.name != new.name
            || ![old, new].into_iter().all(flat_class)
            || !new.fields.iter().all(|(name, ty, _)| old.field_type(name) == Some(ty))
        {
            return None;
        }
        Some(Self { old, new, first: HashMap::new() })
    }

    /// Return the first row with this migrated key only if the two original
    /// keys compared unequal. Existing equal keys are not a new collision.
    pub(super) fn observe(&mut self, old: &Value, new: &Value, index: usize) -> Option<usize> {
        let original = key(self.old, old)?;
        let migrated = key(self.new, new)?;
        match self.first.entry(migrated) {
            Entry::Vacant(slot) => { slot.insert((original, index)); None }
            Entry::Occupied(slot) => {
                let (first, index) = slot.get();
                (first != &original).then_some(*index)
            }
        }
    }
}

fn flat_class(def: &StructDef) -> bool {
    !def.is_value && def.type_params.is_empty() && def.generic_instance.is_none()
        && def.implements.is_empty()
        && def.fields.iter().all(|(_, ty, _)|
            matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Str))
}

fn key(def: &StructDef, value: &Value) -> Option<Vec<Scalar>> {
    let Value::Obj(value) = value else { return None };
    let value = value.try_borrow().ok()?;
    if value.key != def.key || value.fields.len() != def.fields.len() {
        return None;
    }
    // Checked constructors and hot migration both store declaration order.
    // Decline other layouts rather than inferring equality from a partial key.
    def.fields.iter().zip(&value.fields).map(|((name, ty, _), (field, value))| {
        if name != field { return None; }
        match (ty, value) {
            (Type::Bool, Value::Bool(value)) => Some(Scalar::Bool(*value)),
            (Type::Int(_), Value::Int(value)) => Some(Scalar::Int(*value)),
            (Type::UInt(_), Value::UInt(value)) => Some(Scalar::UInt(*value)),
            (Type::Str, Value::Str(value)) => Some(Scalar::Str(value.clone())),
            _ => None,
        }
    }).collect()
}
