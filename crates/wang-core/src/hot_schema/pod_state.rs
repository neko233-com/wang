//! Exact nominal and flat-lane custody for direct POD hot globals.
use super::{function::local_owner, identity::Module, Reload};
use std::collections::HashMap;

use crate::checker::{CheckedProject, GlobalDef, StructDef};
use crate::layout::{ValueFieldKind, ValueLayout};
use crate::types::{FloatTy, IntTy, Type, UIntTy};
use crate::Diagnostic;

pub(crate) fn declared_hosted_global(
    structs: &HashMap<String, StructDef>,
    entry: usize,
    global: &GlobalDef,
    actual: &Type,
) -> bool {
    let Type::Struct(key) = &global.ty else {
        return false;
    };
    global.module == entry
        && global.hot
        && global.mutable
        && !global.is_pub
        && global.init.is_some()
        && actual == &global.ty
        && structs.get(key).is_some_and(|def| {
            def.key == *key
                && def.module == entry
                && def.is_value
                && def.type_params.is_empty()
                && def.generic_instance.is_none()
                && (1..=4).contains(&def.fields.len())
                && def.fields.iter().all(|(_, ty, _)| {
                    matches!(
                        ty,
                        Type::Int(IntTy::I32 | IntTy::I64)
                            | Type::UInt(UIntTy::U32 | UIntTy::U64)
                            | Type::Float(FloatTy::F32)
                    )
                })
        })
}

/// The declaration pass cannot inspect the computed layout. Do not issue a
/// runnable hosted project until the exact checked record lanes close.
pub(crate) fn check_hosted_globals(project: &CheckedProject) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    let mut async_functions: Vec<_> = project.functions.values().filter(|f| f.is_async).collect();
    async_functions.sort_by_key(|f| (f.module, f.span.start, f.span.end));
    for f in async_functions {
        errors.push(Diagnostic::error_code(
            Some(project.modules[f.module].source.clone()),
            f.span,
            "E_HOSTED_SOURCE_TASK",
            "hosted POD source does not admit async functions",
        ));
    }
    for global in project.globals_in_initialization_order() {
        let Type::Struct(key) = &global.ty else {
            continue;
        };
        let Some(def) = project.structs.get(key).filter(|def| def.is_value) else {
            continue;
        };
        let layout = project.value_layout(key).and_then(|l| flat_lanes(def, l));
        if !declared_hosted_global(&project.structs, project.entry, global, &global.ty)
            || !local_owner(project, def.module)
            || layout.is_none()
        {
            errors.push(Diagnostic::error_code(
                Some(project.modules[global.module].source.clone()),
                global.span,
                "E_HOSTED_HOT_POD_LAYOUT",
                "hosted hot value globals require a checked flat local POD layout",
            ));
        }
    }
    errors
}

fn flat_lanes(def: &StructDef, layout: &ValueLayout) -> Option<[bool; 4]> {
    if !def.is_value
        || !def.type_params.is_empty()
        || def.generic_instance.is_some()
        || def.fields.len() != layout.fields.len()
        || !layout.is_pod()
        || !matches!(layout.size, 4 | 8 | 12 | 16)
        || !matches!(layout.align, 4 | 8)
    {
        return None;
    }
    let mut used = [false; 4];
    for ((name, ty, _), field) in def.fields.iter().zip(&layout.fields) {
        let slot = field.checked_slot(ty)?;
        let required_align = match slot.kind {
            ValueFieldKind::Int32 | ValueFieldKind::UInt32 | ValueFieldKind::Float32 => 4,
            ValueFieldKind::Int64 | ValueFieldKind::UInt64 => 8,
            _ => return None,
        };
        if name != &field.name
            || field.align != required_align
            || field.offset % required_align != 0
        {
            return None;
        }
        for lane in used.get_mut(slot.words())? {
            if *lane {
                return None;
            }
            *lane = true;
        }
    }
    Some(used)
}

impl Reload<'_> {
    pub(crate) fn keeps_direct_pod(
        &self,
        previous: &CheckedProject,
        next: &CheckedProject,
        from: &str,
        to: &str,
        bits: &[u32; 4],
    ) -> bool {
        let (Some(old), Some(new)) = (previous.structs.get(from), next.structs.get(to)) else {
            return false;
        };
        let (Some(old_root), Some(new_root), Some(owner)) = (
            previous.modules.get(previous.entry),
            next.modules.get(next.entry),
            self.modules.old.get(old.module),
        ) else {
            return false;
        };
        if old.key != from
            || new.key != to
            || old.name != new.name
            || old_root.path != new_root.path
            || old_root.package_root != new_root.package_root
            || !matches!(owner, Module::Entry | Module::File(_))
            || self.modules.new.get(new.module) != Some(owner)
            || !local_owner(previous, old.module)
            || !local_owner(next, new.module)
        {
            return false;
        }
        let (Some(a), Some(b)) = (previous.value_layout(from), next.value_layout(to)) else {
            return false;
        };
        let (Some(old_lanes), Some(new_lanes)) = (flat_lanes(old, a), flat_lanes(new, b)) else {
            return false;
        };
        // Every signed/unsigned/Float32 scalar payload has a defined bit
        // representation. Do not project/repack floats: that could alter NaN
        // bits. Holes and unused carrier words, however, must remain zero.
        old_lanes == new_lanes
            && old_lanes
                .iter()
                .zip(bits)
                .all(|(used, word)| *used || *word == 0)
            && a.fingerprint() == b.fingerprint()
    }
}
