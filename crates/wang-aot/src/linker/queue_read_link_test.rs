use object::{
    read::pe::PeFile64, Architecture, BinaryFormat, LittleEndian, Object, ObjectKind,
    ObjectSection, ObjectSymbol, RelocationTarget, SectionKind,
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, env, fs, os::windows::fs::MetadataExt, path::PathBuf};

#[test]
#[ignore = "links three ordinary Win64 queue fixtures; does not launch the PEs"]
fn checked_queue_reads_link_present_and_empty_win64_cases() {
    assert!(env::var_os("WANG_AOT_CC").is_none(), "hosted override is not this fixture");
    let parent = PathBuf::from(env::var_os("WANG_TEST_QUEUE_READ_LINK_DIR").unwrap());
    let meta = fs::symlink_metadata(&parent).unwrap();
    assert!(parent.is_absolute() && meta.is_dir() && meta.file_attributes() & 0x400 == 0);
    let output = parent.canonicalize().unwrap().join("linked");
    fs::create_dir(&output).unwrap();

    for (name, source, uses_pop, uses_peek) in [
        ("fifo", include_str!("../../../../tests/fixtures/checked-queue-fifo.wang"), true, true),
        ("empty-dequeue", include_str!("../../../../tests/fixtures/checked-queue-empty-dequeue.wang"), true, false),
        ("empty-peek", include_str!("../../../../tests/fixtures/checked-queue-empty-peek.wang"), false, true),
    ] {
        let dir = output.join(name);
        fs::create_dir(&dir).unwrap();
        let build = crate::tests::in_memory_build(source);
        let compiled = crate::build_bin_with_plan(&build, Some(&dir), false, None, false).unwrap();
        assert_eq!(compiled.target, "x86_64-pc-windows-msvc");
        assert!(compiled.pe_runtime.is_some(), "ordinary in-tree linker was not selected");

        let code = fs::read(&compiled.object).unwrap();
        let object = object::File::parse(code.as_slice()).unwrap();
        assert_eq!(object.format(), BinaryFormat::Coff);
        assert_eq!(object.kind(), ObjectKind::Relocatable);
        assert_eq!(object.architecture(), Architecture::X86_64);
        let mut calls = BTreeSet::new();
        for section in object.sections().filter(|s| s.kind() == SectionKind::Text) {
            for (_, reloc) in section.relocations() {
                let RelocationTarget::Symbol(id) = reloc.target() else { continue };
                let symbol = object.symbol_by_index(id).unwrap();
                if symbol.is_undefined() {
                    calls.insert(symbol.name().unwrap());
                }
            }
        }
        assert!(calls.contains("wang_queue_len") && calls.contains("wang_fail"));
        assert_eq!(calls.contains("wang_queue_pop"), uses_pop);
        assert_eq!(calls.contains("wang_queue_peek"), uses_peek);
        assert!(!calls.contains("wang_list_get"), "ordinary Queue is a ring, not a List");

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
        println!("queue-read-win64-link/1 case={name} source={:x} obj={:x} pe={:x}",
            Sha256::digest(source.as_bytes()), Sha256::digest(&code), Sha256::digest(&pe));
    }
}
