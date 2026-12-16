//! Container / class-instance values crossing the C ABI.
//!
//! The registry lives on the engine: every `List` / `Map` / `Set` / `Queue` /
//! `Array` / `Obj` handed to the host is registered under an opaque
//! [`WangValueHandle`]. The host reads, writes, iterates and releases through
//! the `wang_embed_value_*` entry points; the engine drops its clone when the
//! host releases the handle or shuts the engine down.
//!
//! Lifecycle rules:
//!
//! * A handle is valid only on the engine that produced it.
//! * After `wang_embed_value_release` the handle is dead; every later op
//!   returns [`WangStatus::StaleHandle`] instead of crashing.
//! * Container entries are cloned across the boundary; mutating a registered
//!   value through the ABI mutates the same interpreter-side backing cell.

use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU64, Ordering::Relaxed},
    Arc, Weak,
};

use wang_core::{checker::CheckedProject, value::{values_equal, Obj, Value}};

use crate::abi::{WangStatus, WangValueHandle};

// Only token allocation is shared. Registry data (and access) stays per-engine.
static LAST_TOKEN: AtomicU64 = AtomicU64::new(0);

fn issue(last: &AtomicU64) -> Result<WangValueHandle, WangStatus> {
    // Relaxed ordering only needed for uniqueness; no engine state is
    // published by this counter. Zero is reserved and exhaustion never wraps.
    let mut prior = last.load(Relaxed);
    loop {
        let next = prior.checked_add(1).ok_or(WangStatus::Unknown)?;
        match last.compare_exchange_weak(prior, next, Relaxed, Relaxed) {
            Ok(_) => return Ok(next),
            Err(actual) => prior = actual,
        }
    }
}

// Weak allocation identity does not retain a retired project or mistake a
// recycled ordinal/epoch for the same checked program.
#[derive(Clone, Default)]
pub(crate) struct ValueOrigin(Option<Weak<CheckedProject>>);

impl ValueOrigin {
    pub(crate) fn from_project(project: Option<&Arc<CheckedProject>>) -> Self {
        Self(project.map(Arc::downgrade))
    }

    pub(crate) fn same_as(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Weak::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

struct Entry {
    value: Value,
    origin: ValueOrigin,
}

/// Engine-owned table of cross-boundary values.
#[derive(Default)]
pub struct ValueRegistry {
    entries: HashMap<WangValueHandle, Entry>,
}

impl ValueRegistry {
    /// Register a value and return its host-facing handle.
    pub fn register(&mut self, value: Value) -> Result<WangValueHandle, WangStatus> {
        self.register_from(value, ValueOrigin::default())
    }

    pub(crate) fn register_from(
        &mut self,
        value: Value,
        origin: ValueOrigin,
    ) -> Result<WangValueHandle, WangStatus> {
        // Covers explicit child retention as well as top-level results.
        // Refuse before issuing a token or changing the caller's slot.
        if crate::values::runtime_resource(&value) {
            return Err(WangStatus::UnsupportedValue);
        }
        let handle = issue(&LAST_TOKEN)?;
        self.entries.insert(handle, Entry { value, origin });
        Ok(handle)
    }

    pub fn get(&self, handle: WangValueHandle) -> Result<&Value, WangStatus> {
        self.entries.get(&handle).map(|entry| &entry.value).ok_or(WangStatus::StaleHandle)
    }

    pub fn get_mut(&mut self, handle: WangValueHandle) -> Result<&mut Value, WangStatus> {
        self.entries.get_mut(&handle).map(|entry| &mut entry.value).ok_or(WangStatus::StaleHandle)
    }

    pub(crate) fn origin(&self, handle: WangValueHandle) -> Result<&ValueOrigin, WangStatus> {
        self.entries.get(&handle).map(|entry| &entry.origin).ok_or(WangStatus::StaleHandle)
    }

    pub(crate) fn get_from(
        &self,
        handle: WangValueHandle,
        origin: &ValueOrigin,
    ) -> Result<&Value, WangStatus> {
        let entry = self.entries.get(&handle).ok_or(WangStatus::StaleHandle)?;
        if !entry.origin.same_as(origin) {
            return Err(WangStatus::Invalid);
        }
        Ok(&entry.value)
    }

    /// Drop the registered clone. Releasing twice is a stale-handle error.
    pub fn release(&mut self, handle: WangValueHandle) -> Result<(), WangStatus> {
        self.entries
            .remove(&handle)
            .ok_or(WangStatus::StaleHandle)?;
        Ok(())
    }

    pub fn len(&self, handle: WangValueHandle) -> Result<usize, WangStatus> {
        let value = self.get(handle)?;
        Ok(value_len(value))
    }

    pub fn live_count(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_tokens_never_wrap_or_return_zero_at_exhaustion() {
        let last = AtomicU64::new(u64::MAX - 1);
        assert_eq!(issue(&last), Ok(u64::MAX));
        assert_eq!(issue(&last), Err(WangStatus::Unknown));
        assert_eq!(issue(&last), Err(WangStatus::Unknown));
        assert_eq!(last.load(Relaxed), u64::MAX);
    }
}

/// Number of elements / pairs / fields in a container.
pub fn value_len(value: &Value) -> usize {
    match value {
        Value::Array(v) => v.borrow().len(),
        Value::List(v) => v.borrow().len(),
        Value::Set(v) => v.borrow().len(),
        Value::Queue(v) => v.borrow().len(),
        Value::Map(v) => v.borrow().len(),
        Value::Obj(o) => o.borrow().fields.len(),
        Value::Json(_) => 1,
        _ => 0,
    }
}

/// Read an element by ordinal from a sequence (`Array`/`List`/`Set`/`Queue`).
pub fn value_get_index(value: &Value, index: usize) -> Result<Value, WangStatus> {
    match value {
        Value::Array(items) => items
            .borrow()
            .get(index)
            .cloned()
            .ok_or(WangStatus::Invalid),
        Value::List(items) => items
            .borrow()
            .get(index)
            .cloned()
            .ok_or(WangStatus::Invalid),
        Value::Set(items) => items
            .borrow()
            .get(index)
            .cloned()
            .ok_or(WangStatus::Invalid),
        Value::Queue(items) => items
            .borrow()
            .get(index)
            .cloned()
            .ok_or(WangStatus::Invalid),
        _ => Err(WangStatus::Invalid),
    }
}

/// Write an element by ordinal into a sequence.
/// A Set replacement cannot duplicate another ordinal.
pub fn value_set_index(value: &mut Value, index: usize, item: Value) -> Result<(), WangStatus> {
    match value {
        Value::Array(items) => {
            let mut items = items.borrow_mut();
            let slot = items.get_mut(index).ok_or(WangStatus::Invalid)?;
            *slot = item;
            Ok(())
        }
        Value::List(items) => {
            let mut items = items.borrow_mut();
            let slot = items.get_mut(index).ok_or(WangStatus::Invalid)?;
            *slot = item;
            Ok(())
        }
        Value::Set(items) => {
            // Equality can follow shared nested values back to this set.
            // Check under a shared borrow, then mutate only after it ends.
            let duplicate = {
                let entries = items.borrow();
                if index >= entries.len() {
                    return Err(WangStatus::Invalid);
                }
                entries.iter().enumerate().any(|(position, existing)| {
                    position != index && values_equal(existing, &item)
                })
            };
            if duplicate {
                return Err(WangStatus::Invalid);
            }
            items.borrow_mut()[index] = item;
            Ok(())
        }
        Value::Queue(items) => {
            let mut items = items.borrow_mut();
            let slot = items.get_mut(index).ok_or(WangStatus::Invalid)?;
            *slot = item;
            Ok(())
        }
        _ => Err(WangStatus::Invalid),
    }
}

/// Append to a sequence (`Array`/`List`/`Set`/`Queue`).
pub fn value_push(value: &mut Value, item: Value) -> Result<(), WangStatus> {
    match value {
        Value::Array(items) => items.borrow_mut().push(item),
        Value::List(items) => items.borrow_mut().push(item),
        Value::Set(items) => {
            let exists = items.borrow().iter().any(|existing| values_equal(existing, &item));
            if !exists {
                items.borrow_mut().push(item);
            }
        }
        Value::Queue(items) => items.borrow_mut().push_back(item),
        _ => return Err(WangStatus::Invalid),
    }
    Ok(())
}

/// Read a map pair by string key, or a class field by name.
pub fn value_get_key(value: &Value, key: &str) -> Result<Value, WangStatus> {
    match value {
        Value::Map(map) => map
            .borrow()
            .iter()
            .find(|(k, _)| values_equal(k, &Value::str(key)))
            .map(|(_, v)| v.clone())
            .ok_or(WangStatus::Invalid),
        Value::Obj(obj) => obj
            .borrow()
            .get(key)
            .cloned()
            .ok_or(WangStatus::Invalid),
        _ => Err(WangStatus::Invalid),
    }
}

/// Insert/replace a map pair or a class field.
pub fn value_set_key(value: &mut Value, key: &str, item: Value) -> Result<(), WangStatus> {
    match value {
        Value::Map(map) => {
            let mut map = map.borrow_mut();
            if let Some((_, slot)) = map.iter_mut().find(|(k, _)| values_equal(k, &Value::str(key)))
            {
                *slot = item;
            } else {
                map.push((Value::str(key), item));
            }
            Ok(())
        }
        Value::Obj(obj) => {
            let mut obj = obj.borrow_mut();
            if let Some(slot) = obj.fields.iter_mut().find(|(n, _)| n == key) {
                slot.1 = item;
            } else {
                obj.fields.push((key.to_string(), item));
            }
            Ok(())
        }
        _ => Err(WangStatus::Invalid),
    }
}

/// Iterate a container. Returns `(key, value)` for the entry at `cursor`:
/// sequences yield `(ordinal-as-string, element)`; maps/objs yield the stored
/// pair. Returns `None` past the end.
pub fn value_next(value: &Value, cursor: usize) -> Option<(Value, Value)> {
    match value {
        Value::Array(items) => items
            .borrow()
            .get(cursor)
            .map(|v| (Value::str(cursor.to_string()), v.clone())),
        Value::List(items) => items
            .borrow()
            .get(cursor)
            .map(|v| (Value::str(cursor.to_string()), v.clone())),
        Value::Set(items) => items
            .borrow()
            .get(cursor)
            .map(|v| (Value::str(cursor.to_string()), v.clone())),
        Value::Queue(items) => items
            .borrow()
            .get(cursor)
            .map(|v| (Value::str(cursor.to_string()), v.clone())),
        Value::Map(map) => map
            .borrow()
            .get(cursor)
            .map(|(k, v)| (k.clone(), v.clone())),
        Value::Obj(obj) => obj
            .borrow()
            .fields
            .get(cursor)
            .map(|(n, v)| (Value::str(n.clone()), v.clone())),
        _ => None,
    }
}

/// Build a host-side class instance handle payload.
pub fn new_obj(class_name: &str) -> Value {
    Value::obj(Obj {
        key: String::new(),
        name: class_name.to_string(),
        fields: Vec::new(),
    })
}

