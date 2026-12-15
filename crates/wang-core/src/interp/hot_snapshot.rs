//! Reads of mutable snapshot storage during preserving VM preparation only.
use std::cell::{Ref, RefCell};

use crate::value::Value;

pub(super) fn read<'a, T>(cell: &'a RefCell<T>, path: &str) -> Result<Ref<'a, T>, String> {
    cell.try_borrow().map_err(|_| {
        format!("`{path}`: hot state is busy; release the mutable borrow and retry")
    })
}

// An unsupported destination can require a diagnostic before any snapshot
// read. Only the ordinary class name lives inside a mutable cell.
pub(super) fn name(value: &Value) -> String {
    match value {
        Value::Obj(cell) => cell
            .try_borrow()
            .map(|obj| obj.name.clone())
            .unwrap_or_else(|_| "class (busy)".into()),
        _ => value.type_name(),
    }
}

#[cfg(test)]
mod tests;
