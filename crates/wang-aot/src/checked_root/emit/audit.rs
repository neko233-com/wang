//! Postcondition on this producer's fresh unlinked object, not an
//! authenticator for arbitrary cache bytes or a runtime closure proof.
use super::{Hook, RootPlan, BODY, IMAGE, IMAGE_SIZE, PC1, RESUME};
use object::{
    pe, Architecture, BinaryFormat, Object, ObjectSection, ObjectSymbol, RelocationFlags,
    RelocationTarget, SectionFlags, SectionKind, SymbolKind,
};
use std::collections::{HashMap, HashSet};

const BAD: &str = "AOT invalid checked FS root object";

fn permitted_import(name: &str) -> bool {
    // No old scheduler, synchronous fallback, ordinary failure bridge,
    // plugin dispatch, test runtime, generated user entry or FFI import.
    matches!(name,
        "wang_print_int" | "wang_println_int" | "wang_print_bool" | "wang_println_bool"
        | "wang_print_str" | "wang_println_str" | "wang_str_new" | "wang_str_from_int"
        | "wang_str_concat_imm" | "wang_rt_free_str" | "__chkstk"
    ) || [
        Hook::Run, Hook::After, Hook::Observe, Hook::Cancel,
        Hook::WorkerStop, Hook::WorkerFault, Hook::BodyFault,
    ].iter().any(|hook| hook.abi().0 == name)
}

pub(super) fn check(bytes: &[u8], proof: &RootPlan) -> Result<(), String> {
    let file = object::File::parse(bytes).map_err(|e| format!("{BAD}: {e}"))?;
    if file.format() != BinaryFormat::Coff || file.architecture() != Architecture::X86_64 {
        return Err(BAD.into());
    }
    let mut definitions = HashMap::new();
    let mut imports = HashSet::new();
    for s in file.symbols() {
        let name = s.name().map_err(|_| BAD)?;
        if s.is_undefined() {
            if s.is_weak() || !permitted_import(name) || !imports.insert(name) {
                return Err(format!("{BAD}: unexpected import {name}"));
            }
        } else if s.is_definition() {
            if s.is_weak() || s.is_global() != matches!(name, "main" | IMAGE)
                || s.kind() == SymbolKind::Text && !matches!(name, "main" | BODY | RESUME | PC1)
                || definitions.insert(name, s.index()).is_some()
            {
                return Err(format!("{BAD}: unexpected definition {name}"));
            }
        }
    }
    let mut addresses = Vec::new();
    for name in ["main", BODY, RESUME, PC1] {
        let s = file.symbol_by_index(*definitions.get(name).ok_or(BAD)?).map_err(|_| BAD)?;
        let section = s.section_index().ok_or(BAD)?;
        if s.kind() != SymbolKind::Text
            || addresses.iter().any(|&(i, address, _)| i == section && address == s.address())
            || file.section_by_index(section).map_err(|_| BAD)?.kind() != SectionKind::Text
        {
            return Err(BAD.into());
        }
        addresses.push((section, s.address(), name));
    }

    let image = file.symbol_by_index(*definitions.get(IMAGE).ok_or(BAD)?).map_err(|_| BAD)?;
    let section = file.section_by_index(image.section_index().ok_or(BAD)?).map_err(|_| BAD)?;
    let SectionFlags::Coff { characteristics } = section.flags() else { return Err(BAD.into()) };
    let start = image.address().checked_sub(section.address()).ok_or(BAD)?;
    let end = start.checked_add(IMAGE_SIZE as u64).ok_or(BAD)?;
    let data = section.data_range(image.address(), IMAGE_SIZE as u64).map_err(|_| BAD)?.ok_or(BAD)?;
    if image.kind() != SymbolKind::Data || section.align() < 8 || start % 8 != 0
        || !characteristics.contains(pe::IMAGE_SCN_MEM_READ)
        || characteristics.intersects(pe::IMAGE_SCN_MEM_EXECUTE | pe::IMAGE_SCN_MEM_WRITE)
        || data != proof.record().as_slice()
    {
        return Err(format!("{BAD}: anchor storage or roles"));
    }
    let mut pointers = HashSet::new();
    for (offset, relocation) in section.relocations() {
        if offset >= end || offset.saturating_add(8) <= start { continue; }
        let target = match offset.checked_sub(start) {
            Some(0) => BODY,
            Some(8) => RESUME,
            _ => return Err(BAD.into()),
        };
        if !pointers.insert(target) || relocation.addend() != 0
            || relocation.target() != RelocationTarget::Symbol(definitions[target])
            || !matches!(relocation.flags(), RelocationFlags::Coff { typ }
                if typ == pe::IMAGE_REL_AMD64_ADDR64)
        {
            return Err(format!("{BAD}: malformed {target} address"));
        }
    }
    if pointers.len() != 2 { return Err(format!("{BAD}: missing addresses")); }

    // Check the actual emitting role, not a global bag of imports. The
    // fresh object has just four text definitions; COFF stores their
    // section offsets, but does not require function sizes.
    let mut required = HashSet::from([
        ("main", BODY), ("main", RESUME), ("main", IMAGE), ("main", Hook::Run.abi().0),
        (BODY, Hook::After.abi().0), (BODY, Hook::Observe.abi().0), (BODY, RESUME),
        (RESUME, Hook::WorkerStop.abi().0), (RESUME, PC1), (PC1, Hook::WorkerStop.abi().0),
    ]);
    if proof.cancel.is_some() {
        required.insert((BODY, Hook::Cancel.abi().0));
    } else if imports.contains(Hook::Cancel.abi().0) {
        return Err(format!("{BAD}: unexpected Cancel"));
    }
    #[cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))]
    if matches!(&proof.end, super::RootEnd::Abort { .. }) {
        required.insert((BODY, Hook::BodyFault.abi().0));
    }
    let mut allowed = required.clone();
    allowed.insert((BODY, Hook::BodyFault.abi().0));
    allowed.insert((PC1, Hook::WorkerFault.abi().0));
    for text in file.sections().filter(|s| s.kind() == SectionKind::Text) {
        for (offset, relocation) in text.relocations() {
            let RelocationTarget::Symbol(index) = relocation.target() else { continue };
            let s = file.symbol_by_index(index).map_err(|_| BAD)?;
            let target = s.name().map_err(|_| BAD)?;
            if !target.starts_with("wang_fs_root_") { continue; }
            let pc = text.address().checked_add(offset).ok_or(BAD)?;
            let (_, _, caller) = addresses.iter().copied()
                .filter(|&(section, start, _)| section == text.index() && start <= pc)
                .max_by_key(|&(_, start, _)| start).ok_or(BAD)?;
            let Some(edge) = allowed.iter().find(|&&(from, to)| from == caller && to == target)
                else { return Err(format!("{BAD}: unexpected {caller} -> {target}")) };
            if !matches!(target, IMAGE | BODY | RESUME | PC1) && !s.is_undefined() {
                return Err(format!("{BAD}: local runtime substitute"));
            }
            #[cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))]
            if matches!(&proof.end, super::RootEnd::Abort { .. })
                && caller == BODY && target == Hook::BodyFault.abi().0 && !required.contains(edge)
            {
                return Err(format!("{BAD}: duplicate root error edge"));
            }
            required.remove(edge);
        }
    }
    if !required.is_empty() { return Err(format!("{BAD}: missing role reference")); }
    Ok(())
}
