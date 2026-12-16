//! Rebind direct hot function globals without carrying graph-local function keys.
use super::{identity::Module, Reload};
use crate::checker::{CheckedProject, GlobalDef, Res};
use crate::types::Type;
use crate::value::{FnValue, Value};

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::Str)
}

// A virtual archive uses the same synthetic package root for every module.
// Also require the checked file edge, not just a matching path/ordinal.
pub(super) fn local_owner(project: &CheckedProject, id: usize) -> bool {
    let (Some(root), Some(owner)) = (project.modules.get(project.entry), project.modules.get(id))
    else {
        return false;
    };
    if root.ambiguous_link_target
        || owner.ambiguous_link_target
        || owner.is_dep
        || owner.package_root != root.package_root
    {
        return false;
    }
    let root_local = id == project.entry
        || root.aliases.iter().any(|(alias, target)| {
            *target == id && root.source_file_aliases.contains(alias)
        });
    root_local && !project.modules.iter().any(|module| {
        module.package_imports.iter().any(|(_, target)| *target == id)
            || module.aliases.iter().any(|(alias, target)| {
                *target == id && !module.source_file_aliases.contains(alias)
            })
    })
}

fn checked_target(
    project: &CheckedProject,
    module: usize,
    name: &str,
    params: &[Type],
    result: &Type,
) -> bool {
    let key = format!("m{module}::{name}");
    let Some(def) = project.functions.get(&key) else { return false };
    def.key == key
        && def.module == module
        && def.name == name
        && !def.is_async
        && !def.is_extern
        && def.dll.is_none()
        && def.body.is_some()
        && def.type_params.is_empty()
        && !def.is_specialization_template()
        && def.generic_instance.is_none()
        && def.mutable_params.is_empty()
        && def.take_params.is_empty()
        && def.params.iter().map(|(_, ty)| ty).eq(params.iter())
        && &def.ret == result
        && project.resolutions.iter().any(|resolution| {
            matches!(resolution, Res::FnRef { module: owner, name: target }
                if *owner == module && target == name)
        })
}

impl Reload<'_> {
    pub(crate) fn rebind_local_function(
        &self,
        previous: &CheckedProject,
        next: &CheckedProject,
        prior: &GlobalDef,
        replacement: &GlobalDef,
        old: &FnValue,
    ) -> Option<Value> {
        let Type::Fn(params, result) = &prior.ty else { return None };
        let owner = *self.modules.old.get(prior.module)?;
        let old_root = previous.modules.get(previous.entry)?;
        let new_root = next.modules.get(next.entry)?;
        if !prior.hot
            || !replacement.hot
            || prior.name != replacement.name
            || prior.ty != replacement.ty
            || !params.iter().all(scalar)
            || !scalar(result)
            || old.module != prior.module
            || old_root.path != new_root.path
            || old_root.package_root != new_root.package_root
            || !matches!(owner, Module::Entry | Module::File(_))
            || self.modules.new.get(replacement.module) != Some(&owner)
            || !local_owner(previous, prior.module)
            || !local_owner(next, replacement.module)
            || !checked_target(previous, prior.module, &old.name, params, result)
            || !checked_target(next, replacement.module, &old.name, params, result)
        {
            return None;
        }
        // Only the checked name is retained, not the old reference or its module number.
        Some(Value::fn_ref(replacement.module, old.name.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::build_sources;
    use std::sync::Arc;

    const LIVE: &str = r#"
        hot var predicate = baseline;
        fn baseline(value: int32) -> bool { return value > 1; }
        fn tuned(value: int32) -> bool { return value > 0; }
        pub fn choose() { predicate = tuned; }
    "#;

    fn graph(reverse: bool, local: &str) -> Arc<CheckedProject> {
        let entry = if reverse {
            r#"import "peer.wang" as peer; import "local.wang" as local;"#
        } else {
            r#"import "local.wang" as local; import "peer.wang" as peer;"#
        };
        build_sources(
            "main.wang",
            &[
                ("main.wang".into(), entry.into()),
                ("local.wang".into(), local.into()),
                ("peer.wang".into(), LIVE.into()),
            ],
        )
        .unwrap()
    }

    fn slot<'a>(program: &'a CheckedProject, module: &str) -> &'a GlobalDef {
        let owner = program.modules[program.entry].aliases[module];
        &program.globals[&format!("m{owner}::predicate")]
    }

    #[test]
    fn proves_exact_local_function_owner_signature_and_reference() {
        let previous = graph(false, LIVE);
        let prior = slot(&previous, "local");
        let live = FnValue { module: prior.module, name: "tuned".into() };
        let foreign = FnValue { module: slot(&previous, "peer").module, name: "tuned".into() };
        let next = graph(true, LIVE);
        let candidate = slot(&next, "local");
        assert_ne!(prior.module, candidate.module);
        let proof = super::super::preflight(&previous, &next).unwrap();
        assert!(matches!(
            proof.rebind_local_function(&previous, &next, prior, candidate, &live),
            Some(Value::Fn(rebound)) if rebound.module == candidate.module && rebound.name == "tuned"
        ));
        assert!(proof.rebind_local_function(&previous, &next, prior, candidate, &foreign).is_none());

        // Both candidates are valid checked inputs. Neither is executed here.
        let no_reference = LIVE.replace("predicate = tuned;", "");
        let wrong_signature = r#"
            hot var predicate = baseline;
            fn baseline(value: int32) -> bool { return value > 1; }
            fn tuned(value: int64) -> bool { return value > 0; }
            pub fn choose() { let selected = tuned; }
        "#;
        for (source, must_have_ref) in [(no_reference.as_str(), false), (wrong_signature, true)] {
            let next = graph(true, source);
            let candidate = slot(&next, "local");
            assert_eq!(prior.ty, candidate.ty);
            assert_eq!(next.resolutions.iter().any(|resolution| matches!(
                resolution,
                Res::FnRef { module, name } if *module == candidate.module && name == "tuned"
            )), must_have_ref);
            let proof = super::super::preflight(&previous, &next).unwrap();
            assert!(proof.rebind_local_function(&previous, &next, prior, candidate, &live).is_none());
        }
    }
}
