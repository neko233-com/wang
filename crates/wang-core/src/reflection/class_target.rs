//! Top-level metadata has a class-first namespace, unlike field queries.
//! Resolve the declaration before looking at annotations or applying defaults.
use super::field_target;
use crate::ast::Annotation;
use crate::checker::{MetaType, Reflection};

pub const AMBIGUOUS_CLASS_TARGET: &str =
    "E_REFLECT_AMBIGUOUS_TYPE: ambiguous class name in declaration metadata query";

#[derive(Default)]
pub(crate) struct Declaration<'a> {
    pub(crate) kind: &'static str,
    pub(crate) annotations: Option<&'a Vec<Annotation>>,
}

impl Declaration<'_> {
    pub(crate) fn names(&self) -> Vec<String> {
        self.annotations
            .map(|items| items.iter().map(|a| a.name.clone()).collect())
            .unwrap_or_default()
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.annotations.is_some_and(|items| items.iter().any(|a| a.name == name))
    }

    pub(crate) fn get(&self, name: &str, key: &str) -> String {
        self.annotations
            .and_then(|items| items.iter().find(|a| a.name == name))
            .and_then(|a| a.get_arg(key))
            .unwrap_or_default()
    }
}

impl Reflection {
    pub(crate) fn checked_class(&self, target: &str) -> Result<Option<&MetaType>, &'static str> {
        // Visible class keys have exactly the declared name as their final component.
        let entries = self.types.iter().map(|t| (t.name.as_str(), t.key.as_str(), t));
        field_target::select(target, entries).map_err(|_| AMBIGUOUS_CLASS_TARGET)
    }

    pub(crate) fn declaration(&self, target: &str) -> Result<Declaration<'_>, &'static str> {
        let function = || self.find_fn(target).map(|f| Declaration {
            kind: if f.kind == "method" { "method" } else { "fn" },
            annotations: Some(&f.annotations),
        });
        let global = || self.find_global(target).map(|g| Declaration {
            kind: "global",
            annotations: Some(&g.annotations),
        });
        let result = if target.starts_with("fn:") {
            function()
        } else if target.starts_with("global:") {
            global()
        } else if let Some(t) = self.checked_class(target)? {
            Some(Declaration { kind: "type", annotations: Some(&t.annotations) })
        } else if target.starts_with("type:") {
            None
        } else {
            function().or_else(global)
        };
        Ok(result.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests;
