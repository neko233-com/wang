use super::*;
use object::{
    read::pe::PeFile64, Architecture, BinaryFormat, LittleEndian, Object, ObjectKind, ObjectSection,
    ObjectSymbol, RelocationTarget, SectionKind,
};
use sha2::{Digest, Sha256};
use std::{env, fs, os::windows::fs::MetadataExt, path::PathBuf};

const STORAGE_CALLS: [&str; 3] = ["wang_set_len", "wang_list_get", "wang_set_has"];

fn read_coff(bytes: &[u8]) -> object::File<'_> {
    let file = object::File::parse(bytes).unwrap();
    assert_eq!(file.format(), BinaryFormat::Coff);
    assert_eq!(file.kind(), ObjectKind::Relocatable);
    assert_eq!(file.architecture(), Architecture::X86_64);
    file
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

// Link-only fixture. A separate, owned Windows Job must run a copy of the
// measured PE in a directory containing only that PE, not any source or object.
#[test]
#[ignore = "writes one ordinary linked Win64 fixture to externally owned scratch; does not run the PE"]
fn checked_scalar_set_equality_links_an_ordinary_win64_image() {
    assert!(env::var_os("WANG_AOT_CC").is_none(), "hosted override is not this fixture");
    let parent = PathBuf::from(env::var_os("WANG_TEST_SCALAR_SET_LINK_DIR").unwrap());
    let meta = fs::symlink_metadata(&parent).unwrap();
    assert!(parent.is_absolute() && meta.is_dir() && meta.file_attributes() & 0x400 == 0);
    let dir = parent.canonicalize().unwrap().join("linked");
    fs::create_dir(&dir).unwrap();

    // Read actual selected embedded inputs from the same linker, not a
    // runtime next to the test or a recompiled replacement object.
    let roles = [RUNTIME_X64_WIN_PREFIX, RUNTIME_TYPES_PREFIX, RUNTIME_SYNC_PREFIX, RUNTIME_LOG_PREFIX];
    let runtime = roles.map(|role| embedded_asset(role).expect("missing normal runtime role"));
    let images = runtime.map(read_coff);
    for key in STORAGE_CALLS {
        let mut owners = Vec::new();
        for (index, image) in images.iter().enumerate() {
            for symbol in image.symbols().filter(|s| s.is_definition() && s.name().ok() == Some(key)) {
                assert!(symbol.is_global() && !symbol.is_weak());
                let section = image.section_by_index(symbol.section_index().unwrap()).unwrap();
                assert!(section.kind() == SectionKind::Text && section.size() > 0);
                owners.push(index);
            }
        }
        assert_eq!(owners, [1], "normal Types must be the sole owner of {key}");
    }

    let source = include_str!("../../../../tests/fixtures/checked-scalar-set-equality.wang");
    let build = crate::tests::in_memory_build(source);
    let compiled = crate::build_bin_with_plan(&build, Some(&dir), false, None, false).unwrap();
    assert_eq!(compiled.target, "x86_64-pc-windows-msvc");
    assert!(compiled.pe_runtime.is_some(), "ordinary in-tree linker was not selected");
    assert_eq!(compiled.object.parent(), Some(dir.as_path()));
    assert_eq!(compiled.executable.parent(), Some(dir.as_path()));

    let code = fs::read(&compiled.object).unwrap();
    let obj = read_coff(&code);
    let mut referenced = [false; STORAGE_CALLS.len()];
    for section in obj.sections().filter(|s| s.kind() == SectionKind::Text) {
        for (_, relocation) in section.relocations() {
            let RelocationTarget::Symbol(target) = relocation.target() else { continue };
            let symbol = obj.symbol_by_index(target).unwrap();
            if let Some(slot) = STORAGE_CALLS.iter().position(|key| symbol.name().ok() == Some(*key)) {
                assert!(symbol.is_undefined(), "generated object must call the normal runtime");
                referenced[slot] = true;
            }
        }
    }
    assert_eq!(referenced, [true; STORAGE_CALLS.len()]);

    let pe = fs::read(&compiled.executable).unwrap();
    let image = PeFile64::parse(pe.as_slice()).unwrap();
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert_eq!(image.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI);
    let text = image.section_by_name(".text").unwrap();
    assert!(image.entry().checked_sub(text.address()).is_some_and(|off| off < text.size()));
    // PE end uses aligned raw section extents. ObjectSection::file_range()
    // clips the raw extent to the possibly smaller virtual size.
    let physical_end = image.section_table().iter().filter_map(|section| {
        let size = u64::from(section.size_of_raw_data.get(LittleEndian));
        let start = u64::from(section.pointer_to_raw_data.get(LittleEndian));
        (size != 0).then_some(start + size)
    }).max();
    assert_eq!(physical_end, Some(pe.len() as u64), "unexpected PE overlay");
    assert!(image.exports().unwrap().next().is_none());
    let mut write_file = false;
    for import in image.imports().unwrap() {
        let import = import.unwrap();
        assert!(import.library().eq_ignore_ascii_case(b"kernel32.dll"));
        let name = import.name().into_name().expect("unexpected unnamed import");
        write_file |= name == b"WriteFile";
    }
    assert!(write_file, "fixture cannot produce its required stdout");

    println!("scalar-set-win64-link/1 source={} obj={} pe={} fs={} types={} sync={} log={} exe={}",
        digest(source.as_bytes()), digest(&code), digest(&pe), digest(runtime[0]), digest(runtime[1]),
        digest(runtime[2]), digest(runtime[3]), compiled.executable.display());
}
