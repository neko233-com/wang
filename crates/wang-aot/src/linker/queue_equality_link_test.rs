use super::{embedded_asset, RUNTIME_TYPES_PREFIX};
use object::{
    read::pe::PeFile64, Architecture, BinaryFormat, LittleEndian, Object, ObjectKind,
    ObjectSection, ObjectSymbol, RelocationTarget, SectionKind,
};
use sha2::{Digest, Sha256};
use std::{env, fs, os::windows::fs::MetadataExt, path::PathBuf};

#[test]
#[ignore = "requires the refreshed normal Types runtime and emits one ordinary PE without starting it"]
fn checked_queue_equality_links_one_ordinary_win64_image() {
    assert!(env::var_os("WANG_AOT_CC").is_none(), "hosted override is not this fixture");
    let parent = PathBuf::from(env::var_os("WANG_TEST_QUEUE_EQUALITY_LINK_DIR").unwrap());
    let meta = fs::symlink_metadata(&parent).unwrap();
    assert!(parent.is_absolute() && meta.is_dir() && meta.file_attributes() & 0x400 == 0);
    let dir = parent.canonicalize().unwrap().join("linked");
    fs::create_dir(&dir).unwrap();

    let types = embedded_asset(RUNTIME_TYPES_PREFIX).expect("normal Types role must be refreshed");
    let image = object::File::parse(types).unwrap();
    assert_eq!(image.format(), BinaryFormat::Coff);
    assert_eq!(image.kind(), ObjectKind::Relocatable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    let exports: Vec<_> = image.symbols().filter(|sym|
        sym.is_definition() && sym.name().ok() == Some("wang_queue_equal")
    ).collect();
    assert_eq!(exports.len(), 1);
    let symbol = &exports[0];
    assert!(symbol.is_global() && !symbol.is_weak());
    let section = image.section_by_index(symbol.section_index().unwrap()).unwrap();
    assert!(section.kind() == SectionKind::Text && section.size() > 0);

    let unproved = crate::tests::in_memory_build(include_str!(
        "../../../../tests/fixtures/checked-queue-equality-unproved.wang"
    ));
    let compiler = crate::AotCompiler::new(
        &unproved, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false,
    ).unwrap();
    let Err(error) = compiler.compile() else { panic!("unproved Queue fell through to handle equality"); };
    assert!(error.contains(wang_core::ir::NATIVE_QUEUE_EQUALITY_ERROR), "{error}");

    let source = include_str!("../../../../tests/fixtures/checked-queue-equality.wang");
    let build = crate::tests::in_memory_build(source);
    let compiled = crate::build_bin_with_plan(&build, Some(&dir), false, None, false).unwrap();
    assert_eq!(compiled.target, "x86_64-pc-windows-msvc");
    assert!(compiled.pe_runtime.is_some(), "ordinary in-tree linker was not selected");
    let code = fs::read(&compiled.object).unwrap();
    let object = object::File::parse(code.as_slice()).unwrap();
    let mut queue_calls = 0;
    for section in object.sections().filter(|s| s.kind() == SectionKind::Text) {
        for (_, reloc) in section.relocations() {
            let RelocationTarget::Symbol(id) = reloc.target() else { continue };
            let sym = object.symbol_by_index(id).unwrap();
            if sym.name().ok() == Some("wang_queue_equal") {
                assert!(sym.is_undefined(), "queue comparator must come from refreshed Types");
                queue_calls += 1;
            }
            assert_ne!(sym.name().ok(), Some("wang_list_get"));
        }
    }
    assert!(queue_calls > 0, "normal generated code must call the real ring comparator");

    let pe = fs::read(&compiled.executable).unwrap();
    let image = PeFile64::parse(pe.as_slice()).unwrap();
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert_eq!(image.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI);
    let text = image.section_by_name(".text").unwrap();
    assert!(image.entry().checked_sub(text.address()).is_some_and(|off| off < text.size()));
    let raw_end = image.section_table().iter().filter_map(|header| {
        let size = u64::from(header.size_of_raw_data.get(LittleEndian));
        (size != 0).then(|| u64::from(header.pointer_to_raw_data.get(LittleEndian)) + size)
    }).max();
    assert_eq!(raw_end, Some(pe.len() as u64));
    assert!(image.exports().unwrap().next().is_none());
    println!("queue-equality-win64-link/1 source={:x} obj={:x} pe={:x} types={:x}",
        Sha256::digest(source.as_bytes()), Sha256::digest(&code), Sha256::digest(&pe), Sha256::digest(types));
}
