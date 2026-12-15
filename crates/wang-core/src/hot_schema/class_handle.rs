//! A retained Rc is not a class migration. Its object keeps its original key,
//! physical slots and control block. Prove those can be reused, never rewrite.
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::{CheckedProject, Reload, StructDef, Type};
use crate::value::Value;

pub(crate) fn key(ty: &Type) -> Option<&str> {
    let (Type::Rc(inner) | Type::Weak(inner)) = ty else { return None };
    let Type::Struct(key) = inner.as_ref() else { return None };
    Some(key)
}

fn plain(def: &StructDef) -> bool {
    !def.is_value
        && def.type_params.is_empty()
        && def.generic_instance.is_none()
        && def.fields.iter().map(|(name, _, _)| name).eq(def.readonly_fields.iter())
        && def.fields.iter().all(|(_, ty, _)| {
            matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Str)
        })
}

impl Reload<'_> {
    // The caller already proved the same outer handle kind and raw payload key.
    pub(super) fn same_class(
        &self,
        previous: &CheckedProject,
        next: &CheckedProject,
        key: &str,
    ) -> bool {
        let (Some(a), Some(b)) = (previous.structs.get(key), next.structs.get(key)) else {
            return false; // In particular, not a dynamically selected interface.
        };
        let mapping = self.by_class.get(key);
        a.key == key
            && b.key == key
            && a.name == b.name
            && self.modules.old[a.module] == self.modules.new[b.module]
            && plain(a)
            && plain(b)
            && a.fields.len() == b.fields.len()
            && a.fields.iter().zip(&b.fields).all(|((name, ty, _), (other, target, _))| {
                name == other
                    && ty == target
                    && mapping.is_none_or(|m| {
                        m.sources.get(name.as_str()).copied() == Some(name.as_str())
                    })
            })
    }
}

// Exists only while the old globals are held by prepare_globals. An address is
// an equality witness here, not an owning reference or a persistent identity.
#[derive(Default)]
pub(crate) struct Owners<'a>(BTreeMap<&'a str, BTreeSet<usize>>);

impl<'a> Owners<'a> {
    pub(crate) fn note(&mut self, ty: &'a Type, value: &Value) {
        if let (Type::Rc(_), Some(class), Value::Rc(owner)) = (ty, key(ty), value) {
            self.0.entry(class).or_default().insert(Rc::as_ptr(owner) as usize);
        }
    }

    pub(crate) fn accepts(&self, previous: &CheckedProject, class: &str, value: &Value) -> bool {
        match value {
            Value::WeakRc(weak) => {
                // The matching direct owner is checked in its normal migration
                // turn, even if the observer came first. No promotion here.
                weak.strong_count() == 0
                    || self.0.get(class).is_some_and(|ids| ids.contains(&(weak.as_ptr() as usize)))
            }
            Value::Rc(owner) => {
                let Some(def) = previous.structs.get(class) else { return false };
                let Ok(payload) = owner.try_borrow() else { return false };
                let Value::Obj(inner) = &*payload else { return false };
                // Clones of the outer Rc are fine. An independently held inner
                // object could also be copied by normal migration, splitting it.
                if Rc::strong_count(inner) != 1 {
                    return false;
                }
                let Ok(obj) = inner.try_borrow() else { return false };
                obj.key == class
                    && obj.name == def.name
                    && obj.fields.len() == def.fields.len()
                    && obj.fields.iter().zip(&def.fields).all(|((actual, v), (name, ty, _))| {
                        actual == name && match (ty, v) {
                            (Type::Bool, Value::Bool(_)) | (Type::Str, Value::Str(_)) => true,
                            (Type::Int(t), Value::Int(n)) => t.wrap(*n) == *n,
                            (Type::UInt(t), Value::UInt(n)) => t.wrap(*n) == *n,
                            _ => false,
                        }
                    })
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
