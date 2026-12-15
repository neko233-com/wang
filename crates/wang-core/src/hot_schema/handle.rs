//! Cross-generation type equality for handles whose allocation is retained.
//! There is deliberately no Value argument: a weak owner can already be gone.
use std::collections::BTreeMap;

use super::{CheckedProject, Reload, Type};

impl Reload<'_> {
    pub(crate) fn same_handle_type(
        &self,
        previous: &CheckedProject,
        next: &CheckedProject,
        prior: &Type,
        candidate: &Type,
    ) -> bool {
        if let Some(key) = super::class_handle::key(prior) {
            return prior == candidate && self.same_class(previous, next, key);
        }
        let (old, new) = match (prior, candidate) {
            (Type::Rc(a), Type::Rc(b))
            | (Type::Arc(a), Type::Arc(b))
            | (Type::Weak(a), Type::Weak(b)) => (a.as_ref(), b.as_ref()),
            _ => return false,
        };
        let (Type::Enum(a), Type::Enum(b)) = (old, new) else {
            // No remapping of nested payloads or objects carrying old type keys.
            return old == new;
        };

        // Even equal graph-local keys may now name different source modules.
        let (Some(from), Some(to)) = (previous.enums.get(a), next.enums.get(b)) else {
            return false;
        };
        if from.declared_type() != *old
            || to.declared_type() != *new
            || from.name != to.name
            || self.modules.old[from.module] != self.modules.new[to.module]
            || from.variants.len() != to.variants.len()
        {
            return false;
        }

        // Ordinary enums carry only their code. Check the entire domain, not
        // one observed member. The checker already requires unique names/codes.
        if from
            .variants
            .iter()
            .zip(&to.variants)
            .all(|(x, y)| x.name == y.name && x.value == y.value)
        {
            return true;
        }
        let codes: BTreeMap<_, _> = from
            .variants
            .iter()
            .map(|v| (v.name.as_str(), v.value))
            .collect();
        to.variants
            .iter()
            .all(|v| codes.get(v.name.as_str()) == Some(&v.value))
    }
}

#[cfg(test)]
mod tests;
