//! A probe names a declaration in this check, never a display label or a cast.
use std::collections::HashMap;

use crate::checker::{InterfaceDef, StructDef};
use crate::value::Obj;

/// Reserve only the existing wildcard and runtime labels that can collide
/// with declarations. `byte[]`, `value struct`, sums and enum labels are
/// already disjoint from identifiers. These are not new type spellings.
fn intrinsic(name: &str) -> bool {
    matches!(
        name,
        "Any" | Obj::CHANNEL_KEY | Obj::TASK_KEY | Obj::TOKEN_KEY
            | "void" | "bool" | "int" | "uint" | "int32x4" | "float32x4" | "float64"
            | "string" | "json" | "array" | "list" | "map" | "set" | "queue" | "fn"
            | "memview" | "ptr" | "rc" | "weak" | "arc" | "arena" | "arenaref"
    )
}

#[derive(Debug)]
pub(crate) enum Probe<'a> {
    Class(&'a str),
    Interface(&'a str),
}

impl Probe<'_> {
    pub(crate) fn matches(&self, actual: &StructDef) -> bool {
        if actual.is_value || !actual.type_params.is_empty() {
            return false;
        }
        match self {
            Self::Class(key) => actual.key == *key,
            Self::Interface(key) => actual.implements.iter().any(|item| item.as_str() == *key),
        }
    }
}

pub(crate) fn resolve<'a>(
    name: &str,
    classes: &'a HashMap<String, StructDef>,
    interfaces: &'a HashMap<String, InterfaceDef>,
) -> Result<Option<Probe<'a>>, String> {
    if intrinsic(name) {
        return Ok(None);
    }
    let mut candidates = classes
        .values()
        .filter(|def| !def.is_value && def.generic_instance.is_none() && def.name == name)
        .map(|def| Probe::Class(def.key.as_str()))
        .chain(
            interfaces
                .values()
                .filter(|def| def.name == name)
                .map(|def| Probe::Interface(def.key.as_str())),
        );
    let first = candidates.next();
    // Each checked table is keyed by declaration. Even matching shapes from
    // different modules are distinct, and a class cannot shadow an interface.
    if candidates.next().is_some() {
        return Err(format!(
            "ambiguous class or interface name `{name}` in Reflect.IsType"
        ));
    }
    Ok(first)
}

#[cfg(test)]
mod tests;
