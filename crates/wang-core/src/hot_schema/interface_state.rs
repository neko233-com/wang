//! Normalize exact local hot interfaces to their live concrete layouts.
use super::{function::local_owner, identity::Module, Reload};
use crate::{checker::{CheckedProject, FnDef, InterfaceDef, StructDef}, types::Type, value::Value};

use std::collections::HashMap;

const MAX_METHODS: usize = 32;
const MAX_PARAMS: usize = 16;

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::Str)
}

fn simple(method: &FnDef) -> bool {
    !method.is_async
        && method.type_params.is_empty()
        && method.generic_instance.is_none()
        && method.mutable_params.is_empty()
        && method.take_params.is_empty()
        && method.params.len() <= MAX_PARAMS
        && method.params.iter().all(|(_, ty)| scalar(ty))
        && (method.ret == Type::Void || scalar(&method.ret))
}

fn exact_dispatch(project: &CheckedProject, class: &StructDef, interface: &InterfaceDef) -> bool {
    interface.methods.iter().all(|required| {
        // Interface calls build this same key from the live object's
        // concrete layout. Nominal implements permits erased signatures;
        // require the exact checked callable that the VM would select.
        let key = format!("{}::{}", class.key, required.name);
        project.functions.get(&key).is_some_and(|actual| {
            actual.key == key
                && actual.module == class.module
                && actual.name == format!("{}.{}", class.name, required.name)
                && !actual.is_extern
                && actual.dll.is_none()
                && actual.body.is_some()
                && !actual.is_specialization_template()
                && simple(actual)
                && actual.ret == required.ret
                && actual.params.iter().map(|(_, ty)| ty)
                    .eq(required.params.iter().map(|(_, ty)| ty))
        })
    })
}

/// One checked interface pair. Each actual object still supplies its
/// concrete key, while the class/signature proof is shared by all of that
/// class's occurrences in this slot. No object or value is cached here.
pub(crate) struct InterfaceState<'p> {
    previous: &'p CheckedProject,
    next: &'p CheckedProject,
    old: &'p InterfaceDef,
    new: &'p InterfaceDef,
    layouts: HashMap<String, Type>,
}

impl Reload<'_> {
    pub(crate) fn concrete_interface_state(
        &self, previous: &CheckedProject, next: &CheckedProject,
        from: &str, to: &str, value: &Value, path: &str,
    ) -> Result<(Type, Type), String> {
        self.interface_state(previous, next, from, to, path)?.concrete(value, path)
    }

    pub(crate) fn interface_state<'p>(
        &self, previous: &'p CheckedProject, next: &'p CheckedProject,
        from: &str, to: &str, path: &str,
    ) -> Result<InterfaceState<'p>, String> {
        let mismatch = || format!("`{path}`: hot interface contract changed or is not an exact local scalar contract; load cold");
        let old = previous.interfaces.get(from).ok_or_else(mismatch)?;
        let new = next.interfaces.get(to).ok_or_else(mismatch)?;
        let owner = self.modules.old.get(old.module).ok_or_else(mismatch)?;
        let old_root = previous.modules.get(previous.entry).ok_or_else(mismatch)?;
        let new_root = next.modules.get(next.entry).ok_or_else(mismatch)?;
        if old.key != from || new.key != to || old.name != new.name
            || !matches!(owner, Module::Entry | Module::File(_))
            || self.modules.new.get(new.module) != Some(owner)
            || old_root.path != new_root.path || old_root.package_root != new_root.package_root
            || !local_owner(previous, old.module) || !local_owner(next, new.module)
            || old.methods.is_empty() || old.methods.len() > MAX_METHODS
            || old.methods.len() != new.methods.len()
            || !old.methods.iter().all(|prior| {
                simple(prior) && new.methods.iter().find(|m| m.name == prior.name)
                    .is_some_and(|current| simple(current)
                        && prior.ret == current.ret
                        && prior.params.iter().map(|(_, ty)| ty)
                            .eq(current.params.iter().map(|(_, ty)| ty)))
            })
        {
            return Err(mismatch());
        }

        Ok(InterfaceState { previous, next, old, new, layouts: HashMap::new() })
    }
}

impl InterfaceState<'_> {
    pub(crate) fn concrete(&mut self, value: &Value, path: &str) -> Result<(Type, Type), String> {
        let (previous, next, old, new) = (self.previous, self.next, self.old, self.new);
        let bad_impl = || format!("`{path}`: live class no longer has a paired local implementation of interface `{}`; load cold", new.name);
        let Value::Obj(object) = value else { return Err(bad_impl()); };
        let class_key = object.try_borrow()
            .map_err(|_| format!("`{path}`: live hot interface object is currently borrowed"))?
            .key.clone();
        if let Some(layout) = self.layouts.get(&class_key) {
            return Ok((Type::Struct(class_key), layout.clone()));
        }
        let prior = previous.structs.get(&class_key).ok_or_else(bad_impl)?;
        let next_key = format!("m{}::{}", new.module, prior.name);
        let current = next.structs.get(&next_key).ok_or_else(bad_impl)?;
        if prior.key != class_key || current.key != next_key || current.name != prior.name
            || prior.module != old.module || current.module != new.module
            || prior.is_value || current.is_value
            || !prior.type_params.is_empty() || !current.type_params.is_empty()
            || prior.generic_instance.is_some() || current.generic_instance.is_some()
            || !prior.implements.iter().any(|key| key == &old.key)
            || !current.implements.iter().any(|key| key == &new.key)
        {
            return Err(bad_impl());
        }
        if !exact_dispatch(previous, prior, old) || !exact_dispatch(next, current, new) {
            return Err(format!(
                "`{path}`: live class does not provide the exact local method signature and body for interface `{}`; load cold",
                new.name,
            ));
        }
        let layout = Type::Struct(next_key);
        self.layouts.insert(class_key.clone(), layout.clone());
        Ok((Type::Struct(class_key), layout))
    }
}
