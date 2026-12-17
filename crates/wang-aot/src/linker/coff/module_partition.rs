//! Narrow admission for two authored COFF partitions, not a new linker.
use super::{parse_coff, RelIn, SymIn, IMAGE_REL_AMD64_REL32, IMAGE_SCN_MEM_EXECUTE, IMAGE_SCN_MEM_WRITE};
use crate::native_cache::module_root::VerifiedRoot;

const SHAPE: &str = "ordinary scalar partition has ambiguous code, provider or relocation";
const MAX_ROOT_OBJECT: usize = 64 * 1024;

fn e8(data: &[u8], relocation: &RelIn, begin: u32, end: u32) -> Option<()> {
    let off = relocation.offset;
    let opcode = off.checked_sub(1)?;
    let tail = off.checked_add(4)?;
    (relocation.typ == IMAGE_REL_AMD64_REL32 && opcode >= begin && tail <= end
        && data.get(opcode as usize..tail as usize) == Some(&[0xe8, 0, 0, 0, 0][..])).then_some(())
}

fn definition(symbol: &SymIn) -> bool {
    symbol.class == 2 && symbol.section == 1 && symbol.typ == 0x20
}

pub(in crate::linker) fn admit(root: &VerifiedRoot<'_, '_>, ordinary: &[&[u8]]) -> Result<(), String> {
    prove(root, ordinary).ok_or_else(|| SHAPE.into())
}

fn prove(root: &VerifiedRoot<'_, '_>, ordinary: &[&[u8]]) -> Option<()> {
    let owner = root.owner();
    let qualified = owner.symbol();
    if ordinary.len() < 2 || ordinary.len() > 5
        || !std::ptr::eq(*ordinary.first()?, root.object())
        || root.object().len() > MAX_ROOT_OBJECT
        || !qualified.starts_with("wang_module_v1_") || !root.caller().starts_with("wang_m")
        || qualified == root.caller()
    { return None; }

    // Read the same raw symbol/relocation records that the ordinary link
    // consumes. No symbol-size, first-provider, weak alias or fallback
    // inference is allowed for either of the new authored edges.
    let code = parse_coff(root.object(), "scalar root").ok()?;
    let [text] = code.sections.as_slice() else { return None; };
    if text.name != ".text" || text.parent.is_some() || text.chars & IMAGE_SCN_MEM_EXECUTE == 0
        || text.chars & IMAGE_SCN_MEM_WRITE != 0 || text.chars & 0x0000_1000 != 0 // COMDAT
        || text.data.is_empty() || text.declared > u32::try_from(text.data.len()).ok()?
    { return None; }
    let mut caller = None;
    let mut wrapper = None;
    let mut import = None;
    for (index, symbol) in code.symbols.iter().enumerate() {
        let Some(symbol) = symbol else { continue; };
        match (symbol.class, symbol.name.as_str()) {
            (2, name) if name == root.caller() && definition(symbol) && symbol.value == 0
                && caller.replace(index).is_none() => {}
            (2, "main") if definition(symbol) && wrapper.replace(symbol.value).is_none() => {}
            (2, name) if name == qualified && symbol.section == 0 && symbol.value == 0
                && matches!(symbol.typ, 0 | 0x20) && import.replace(index).is_none() => {}
            // Compiler-authored structural symbols only; neither is a provider.
            (3, ".text") if symbol.section == 1 && symbol.value == 0 => {}
            (103, ".file") if symbol.section == -2 && symbol.value == 0 => {}
            _ => return None,
        }
    }
    let (caller, wrapper, import) = (caller?, wrapper?, import?);
    let end = u32::try_from(root.caller_code().len()).ok()?;
    let size = u32::try_from(text.data.len()).ok()?;
    if end > wrapper || wrapper >= size || text.data.get(..end as usize)? != root.caller_code()
        || text.relocs.len() != 2
    { return None; }
    let (mut call_leaf, mut call_caller) = (false, false);
    for relocation in &text.relocs {
        match usize::try_from(relocation.sym).ok()? {
            symbol if symbol == import && !call_leaf && relocation.offset == root.call_operand() => {
                e8(&text.data, relocation, 0, end)?;
                call_leaf = true;
            }
            symbol if symbol == caller && !call_caller => {
                e8(&text.data, relocation, wrapper, size)?;
                call_caller = true;
            }
            _ => return None,
        }
    }
    if !call_leaf || !call_caller { return None; }

    // The selected owner was already proved executable and reloc-free on
    // its exact backend bytes. Recheck the raw provider indices as seen by
    // this linker, and refuse namespace collisions in any embedded role.
    let leaf = parse_coff(owner.object(), "scalar owner").ok()?;
    let [leaf_text] = leaf.sections.as_slice() else { return None; };
    if leaf_text.name != ".text" || !leaf_text.relocs.is_empty() { return None; }
    let mut provider = false;
    for symbol in leaf.symbols.iter().flatten() {
        match (symbol.class, symbol.name.as_str()) {
            (2, name) if name == qualified && definition(symbol) && symbol.value == 0 && !provider => {
                provider = true;
            }
            (3, ".text") if symbol.section == 1 && symbol.value == 0 => {}
            (103, ".file") if symbol.section == -2 && symbol.value == 0 => {}
            _ => return None,
        }
    }
    if !provider { return None; }
    for (index, bytes) in ordinary.iter().enumerate().skip(1) {
        let runtime = parse_coff(bytes, "embedded ordinary runtime").ok()?;
        if runtime.symbols.iter().flatten().any(|symbol|
            symbol.name == qualified || symbol.name == root.caller()
                || (symbol.name == "main" && !(index == 1 && symbol.class == 2
                    && symbol.section == 0 && symbol.value == 0)))
        { return None; }
    }
    Some(())
}
