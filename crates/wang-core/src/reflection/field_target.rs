//! Field metadata has a type-only namespace. Select the declaration before
//! testing for a field, an annotation, or a nonempty answer.
use std::collections::{BTreeMap, BTreeSet};

use crate::checker::{MetaField, MetaType, Reflection, StructDef};

pub const AMBIGUOUS_FIELD_TARGET: &str =
    "E_REFLECT_AMBIGUOUS_TYPE: ambiguous class name in field metadata query";

pub(super) fn select<'a, T>(
    target: &str,
    entries: impl Iterator<Item = (&'a str, &'a str, T)>,
) -> Result<Option<T>, &'static str> {
    let name = target.strip_prefix("type:").unwrap_or(target);
    let mut matches = entries.filter(|(short, key, _)| name == *short || name == *key);
    let Some((_, key, value)) = matches.next() else {
        return Ok(None);
    };
    if matches.any(|(_, other, _)| other != key) {
        return Err(AMBIGUOUS_FIELD_TARGET);
    }
    Ok(Some(value))
}

// Exactly the declarations materialized by Checker::finish. An instance
// does not shadow its own template, and value layouts are not object fields.
pub(crate) fn visible(def: &StructDef) -> bool {
    !def.is_value && def.generic_instance.is_none()
}

pub(crate) fn unambiguous<'a>(target: &str, defs: impl Iterator<Item = &'a StructDef>) -> bool {
    select(
        target,
        defs.filter(|d| visible(d)).map(|d| (d.name.as_str(), d.key.as_str(), ())),
    ).is_ok()
}

#[derive(Default, Debug)]
pub(crate) struct Fields<'a>(&'a [MetaField]);

impl Reflection {
    pub(crate) fn field_target(&self, target: &str) -> Result<Fields<'_>, &'static str> {
        let entries = self.types.iter().map(|t| (t.name.as_str(), t.key.as_str(), t.fields.as_slice()));
        Ok(Fields(select(target, entries)?.unwrap_or_default()))
    }
}

impl Fields<'_> {
    pub(crate) fn names(&self) -> Vec<String> {
        self.0.iter().map(|f| f.name.clone()).collect()
    }

    fn field(&self, name: &str) -> Option<&MetaField> {
        self.0.iter().find(|f| f.name == name)
    }

    pub(crate) fn type_name(&self, field: &str) -> String {
        self.field(field).map(|f| f.ty.to_string()).unwrap_or_default()
    }

    pub(crate) fn annotations(&self, field: &str) -> Vec<String> {
        self.field(field)
            .map(|f| f.annotations.iter().map(|a| a.name.clone()).collect())
            .unwrap_or_default()
    }

    pub(crate) fn get(&self, field: &str, annotation: &str, key: &str) -> String {
        self.field(field)
            .and_then(|f| f.annotations.iter().find(|a| a.name == annotation))
            .and_then(|a| a.get_arg(key))
            .unwrap_or_default()
    }
}

/// Group before filtering to avoid a full scan per type in a dynamic query.
/// Checked keys are unique and contain '::', unlike source identifiers.
pub(super) fn conflicts(types: &[MetaType], fixed: Option<&str>) -> BTreeSet<String> {
    let mut groups = BTreeMap::<&str, Vec<_>>::new();
    for ty in types {
        groups.entry(&ty.name).or_default().push((ty.name.as_str(), ty.key.as_str(), ()));
    }
    let mut conflicts = BTreeSet::new();
    for (name, group) in groups {
        if group.len() > 1 && select(name, group.into_iter()).is_err() {
            for alias in [name.to_owned(), format!("type:{name}")] {
                if fixed.is_none_or(|target| target == alias.as_str()) {
                    conflicts.insert(alias);
                }
            }
        }
    }
    conflicts
}

#[cfg(test)]
mod tests;
