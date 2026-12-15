//! A probe names a declaration in this check, never a display label or a cast.
use std::collections::HashMap;

use crate::checker::{InterfaceDef, StructDef};

#[derive(Debug)]
pub(crate) enum Probe<'a> {
    Class(&'a str),
    Interface(&'a str),
}

impl Probe<'_> {
    pub(crate) fn matches(&self, actual: &StructDef) -> bool {
        if actual.is_value || actual.generic_instance.is_some() || !actual.type_params.is_empty() {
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
    if name == "Any" {
        return Ok(None); // Existing wildcard, not a user declaration.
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
