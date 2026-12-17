//! Structural verification only for the dormant merged typed-frame FS role.
use super::{map_section, parse_coff, ObjIn, TYPED_DEFS};
use object::pe::{
    FileFlags, SectionFlags, SymbolType, IMAGE_FILE_DLL, IMAGE_FILE_EXECUTABLE_IMAGE,
    IMAGE_SCN_MEM_EXECUTE, IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_DTYPE_FUNCTION,
};

fn required_functions() -> impl Iterator<Item = &'static str> {
    TYPED_DEFS.into_iter().chain([
        "mainCRTStartup", "wang_task_i32_poll_ready_v1", "wang_task_i32_run_frame_v1", "__chkstk",
    ])
}

pub(super) fn verify(bytes: &[u8]) -> Result<(), String> {
    let header = bytes.get(..20).ok_or("E_TYPED_TASK_EXECUTOR: short typed-frame COFF header")?;
    let flags = FileFlags(u16::from_le_bytes([header[18], header[19]]));
    if header[16..18] != [0, 0] || flags.contains(IMAGE_FILE_EXECUTABLE_IMAGE)
        || flags.contains(IMAGE_FILE_DLL)
    {
        return Err("E_TYPED_TASK_EXECUTOR: typed-frame role must be relocatable COFF".into());
    }
    // This also checks AMD64 and that each nonempty raw section fits the file.
    let obj = parse_coff(bytes, "typed-frame FS runtime")?;
    let function = SymbolType::from(IMAGE_SYM_DTYPE_FUNCTION).0;
    for name in required_functions() {
        require_definition(&obj, name, function)?;
    }
    // The MASM alias is an external code label, not a PROC symbol.
    require_definition(&obj, "_chkstk", 0)?;
    Ok(())
}

fn require_definition(obj: &ObjIn, name: &str, typ: u16) -> Result<(), String> {
    let inconsistent = || format!("E_TYPED_TASK_EXECUTOR: invalid typed-frame FS definition: {name}");
    let mut defined = false;
    let mut stack_reference = false;
    for sym in obj.symbols.iter().flatten().filter(|s| s.name == name) {
        if sym.class != IMAGE_SYM_CLASS_EXTERNAL.0 || sym.typ != typ {
            return Err(inconsistent());
        }
        // The merge retains MSVC's undefined __chkstk reference in addition
        // to the one actual MASM definition. Common data, weak/absolute symbols,
        // and any additional records are not an alternative provider.
        if name == "__chkstk" && sym.section == 0 && sym.value == 0 && !stack_reference {
            stack_reference = true;
            continue;
        }
        if defined || sym.section <= 0 || !obj.sections.get(sym.section as usize - 1).is_some_and(|sec| {
            map_section(&sec.name) == Some(".text")
                && SectionFlags(sec.chars).contains(IMAGE_SCN_MEM_EXECUTE)
                && (sym.value as usize) < sec.data.len()
        }) {
            return Err(inconsistent());
        }
        defined = true;
    }
    if defined { Ok(()) } else { Err(inconsistent()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use object::write::{Object, SectionId, Symbol, SymbolId, SymbolSection};
    use object::{Architecture, BinaryFormat, Endianness, SectionKind, SymbolFlags, SymbolKind, SymbolScope};
    use std::collections::BTreeMap;

    fn symbol(name: &str, kind: SymbolKind, section: SymbolSection, value: u64) -> Symbol {
        Symbol {
            name: name.as_bytes().to_vec(), value, size: 0, kind, scope: SymbolScope::Linkage,
            weak: false, section, flags: SymbolFlags::None,
        }
    }

    fn object(edit: impl FnOnce(&mut Object<'_>, SectionId, &BTreeMap<&'static str, SymbolId>)) -> Vec<u8> {
        let mut obj = Object::new(BinaryFormat::Coff, Architecture::X86_64, Endianness::Little);
        let text = obj.add_section(Vec::new(), b".text".to_vec(), SectionKind::Text);
        obj.append_section_data(text, &[0xc3; 12], 1);
        let mut ids = BTreeMap::new();
        let reference = obj.add_symbol(symbol("__chkstk", SymbolKind::Text, SymbolSection::Undefined, 0));
        ids.insert("stack reference", reference);
        for (offset, name) in required_functions().enumerate() {
            let id = obj.add_symbol(symbol(name, SymbolKind::Text, SymbolSection::Section(text), offset as u64));
            ids.insert(name, id);
        }
        let alias = obj.add_symbol(symbol("_chkstk", SymbolKind::Data, SymbolSection::Section(text), 11));
        ids.insert("_chkstk", alias);
        edit(&mut obj, text, &ids);
        obj.write().unwrap()
    }

    fn denied(bytes: &[u8], name: &str) {
        let error = verify(bytes).unwrap_err();
        assert!(error.contains(name), "{error}");
    }

    #[test]
    fn typed_frame_role_checks_relocatable_executable_file_backed_input() {
        let valid = object(|_, _, _| {});
        verify(&valid).unwrap();
        let mut image = valid.clone();
        image[18..20].copy_from_slice(&IMAGE_FILE_EXECUTABLE_IMAGE.0.to_le_bytes());
        denied(&image, "relocatable COFF");
        let mut unbacked = valid.clone();
        // Sole section: clear PointerToRawData without changing its raw size.
        unbacked[40..44].fill(0);
        denied(&unbacked, TYPED_DEFS[0]);
        let no_execute = object(|obj, text, _| {
            obj.section_mut(text).flags = object::SectionFlags::Coff {
                characteristics: object::pe::IMAGE_SCN_CNT_CODE,
            };
        });
        denied(&no_execute, TYPED_DEFS[0]);
        let out_of_file = object(|obj, _, ids| {
            obj.symbol_mut(ids["wang_task_i32_run_frame_v1"]).value = 12;
        });
        denied(&out_of_file, "wang_task_i32_run_frame_v1");
    }

    #[test]
    fn typed_frame_role_requires_ordinary_and_frame_owners_as_functions() {
        for name in ["mainCRTStartup", "wang_task_i32_poll_ready_v1", "wang_task_i32_run_frame_v1"] {
            let missing = object(|obj, _, ids| {
                obj.symbol_mut(ids[name]).name = b"not-a-required-definition".to_vec();
            });
            denied(&missing, name);
            let data_label = object(|obj, _, ids| {
                obj.symbol_mut(ids[name]).kind = SymbolKind::Data;
            });
            denied(&data_label, name);
        }
    }

    #[test]
    fn typed_frame_role_distinguishes_stack_definition_reference_and_label() {
        let only_reference = object(|obj, _, ids| {
            obj.symbol_mut(ids["__chkstk"]).name = b"not-the-stack-definition".to_vec();
        });
        denied(&only_reference, "__chkstk");
        let false_reference = object(|obj, _, ids| {
            obj.symbol_mut(ids["stack reference"]).value = 16;
        });
        denied(&false_reference, "__chkstk");
        let duplicate = object(|obj, text, _| {
            obj.add_symbol(symbol("__chkstk", SymbolKind::Text, SymbolSection::Section(text), 0));
        });
        denied(&duplicate, "__chkstk");
        let not_a_proc = object(|obj, _, ids| { obj.symbol_mut(ids["__chkstk"]).kind = SymbolKind::Data; });
        denied(&not_a_proc, "__chkstk");
        let not_a_label = object(|obj, _, ids| { obj.symbol_mut(ids["_chkstk"]).kind = SymbolKind::Text; });
        denied(&not_a_label, "definition: _chkstk");
    }
}
