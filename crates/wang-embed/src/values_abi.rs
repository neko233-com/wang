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

use wang_core::value::{values_equal, Obj, Value};

use crate::abi::{WangStatus, WangValueHandle};

/// Engine-owned table of cross-boundary values.
#[derive(Default)]
pub struct ValueRegistry {
    next: u64,
    entries: HashMap<WangValueHandle, Value>,
}

impl ValueRegistry {
    /// Register a value and return its host-facing handle.
    pub fn register(&mut self, value: Value) -> WangValueHandle {
        self.next += 1;
        self.entries.insert(self.next, value);
        self.next
    }

    pub fn get(&self, handle: WangValueHandle) -> Result<&Value, WangStatus> {
        self.entries
            .get(&handle)
            .ok_or(WangStatus::StaleHandle)
    }

    pub fn get_mut(&mut self, handle: WangValueHandle) -> Result<&mut Value, WangStatus> {
        self.entries
            .get_mut(&handle)
            .ok_or(WangStatus::StaleHandle)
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
            let mut items = items.borrow_mut();
            let slot = items.get_mut(index).ok_or(WangStatus::Invalid)?;
            *slot = item;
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
        Value::Set(items) => items.borrow_mut().push(item),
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

