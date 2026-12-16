//! Link exact authored Float64 text fixtures without starting a PE.

use super::{
    dynamic_pow_link_test::bounded_artifact, embedded_asset, RUNTIME_LOG_PREFIX,
    RUNTIME_SYNC_PREFIX, RUNTIME_TYPES_PREFIX, RUNTIME_X64_WIN_PREFIX,
};
use object::{
    read::pe::PeFile64, Architecture, BinaryFormat, LittleEndian, Object, ObjectKind,
    ObjectSection, ObjectSymbol, RelocationTarget, SectionKind,
};
use sha2::{Digest, Sha256};
use std::{env, fs, os::windows::fs::MetadataExt, path::PathBuf};

const SOURCE: &str = include_str!("../../../../tests/fixtures/checked-float64-text-literals.wang");
const MAX_ARTIFACT_BYTES: u64 = 8 * 1024 * 1024;
const PARSER: &str = "wang_str_to_f64";

#[test]
#[ignore = "links the authored Float64 text program in owned Win64 scratch; does not run it"]
fn checked_float64_text_literals_link_one_ordinary_win64_image() {
    link_float64_text(SOURCE, "linked-float64-text-v1");
}

#[test]
#[ignore = "links the authored suffix refusal in owned Win64 scratch; does not run it"]
fn checked_float64_text_suffix_refusal_links_one_ordinary_win64_image() {
    link_float64_text(
        include_str!("../../../../tests/fixtures/checked-float64-text-reject-suffix.wang"),
        "linked-float64-text-reject-suffix-v1",
    );
}

#[test]
#[ignore = "links the authored exponent refusal in owned Win64 scratch; does not run it"]
fn checked_float64_text_exponent_refusal_links_one_ordinary_win64_image() {
    link_float64_text(
        include_str!("../../../../tests/fixtures/checked-float64-text-reject-exponent.wang"),
        "linked-float64-text-reject-exponent-v1",
    );
}

fn link_float64_text(source: &str, leaf: &str) {
    assert!(env::var_os("WANG_AOT_CC").is_none(), "expected the in-tree linker");
    let parent = PathBuf::from(env::var_os("WANG_TEST_FLOAT64_TEXT_LINK_DIR").unwrap());
    let meta = fs::symlink_metadata(&parent).unwrap();
    assert!(parent.is_absolute() && meta.is_dir() && meta.file_attributes() & 0x400 == 0);

    // The outer runner supplies independently verified normal-role object
    // digests in this exact FS, Types, Sync, Log order. Do not silently use
    // a partial asset set, a stale Types object, or another runtime profile.
    let pins = env::var("WANG_TEST_FLOAT64_TEXT_RUNTIME_SHA256").unwrap();
    let parsed = pins.split(',').collect::<Vec<_>>();
    assert_eq!(parsed.len(), 4);
    let runtime_pins = [
        RUNTIME_X64_WIN_PREFIX,
        RUNTIME_TYPES_PREFIX,
        RUNTIME_SYNC_PREFIX,
        RUNTIME_LOG_PREFIX,
    ]
    .into_iter()
    .zip(parsed)
    .map(|(prefix, expected)| {
        assert_eq!(expected.len(), 64);
        assert!(expected.bytes().all(|b| b.is_ascii_hexdigit()));
        let asset = embedded_asset(prefix).expect("all four normal Win64 roles must be embedded");
        let digest = format!("{:x}", Sha256::digest(asset));
        assert!(digest.eq_ignore_ascii_case(expected), "embedded role drift: {prefix}");
        if prefix == RUNTIME_TYPES_PREFIX {
            let object = object::File::parse(asset).unwrap();
            assert_eq!(object.format(), BinaryFormat::Coff);
            assert_eq!(object.architecture(), Architecture::X86_64);
            let parser = object.symbols().find(|symbol| {
                symbol.is_definition() && symbol.is_global() && !symbol.is_weak()
                    && symbol.name().ok() == Some(PARSER)
            }).expect("normal Types must define the parser");
            let section = object.section_by_index(parser.section_index().unwrap()).unwrap();
            assert_eq!(section.kind(), SectionKind::Text);
        }
        digest
    })
    .collect::<Vec<_>>();

    let dir = parent.canonicalize().unwrap().join(leaf);
    fs::create_dir(&dir).unwrap();
    let build = crate::tests::in_memory_build(source);
    let linked = crate::build_bin_with_plan(&build, Some(&dir), false, None, false).unwrap();
    assert_eq!(linked.target, "x86_64-pc-windows-msvc");
    assert!(linked.pe_runtime.is_some(), "expected an ordinary self-linked image");

    let mut inventory = fs::read_dir(&dir).unwrap().take(3)
        .map(|entry| entry.unwrap().path()).collect::<Vec<_>>();
    let mut expected = vec![linked.object.clone(), linked.executable.clone()];
    inventory.sort_unstable();
    expected.sort_unstable();
    assert_eq!(inventory, expected, "unexpected linked artifact or sidecar");
    let mut left = MAX_ARTIFACT_BYTES;
    let coff = bounded_artifact(&linked.object, &dir, &mut left);
    let pe = bounded_artifact(&linked.executable, &dir, &mut left);

    let object = object::File::parse(coff.as_slice()).unwrap();
    assert_eq!(object.format(), BinaryFormat::Coff);
    assert_eq!(object.kind(), ObjectKind::Relocatable);
    assert_eq!(object.architecture(), Architecture::X86_64);
    let dynamic_edges = object.sections().filter(|s| s.kind() == SectionKind::Text)
        .flat_map(|s| s.relocations())
        .filter(|(_, relocation)| {
            let RelocationTarget::Symbol(id) = relocation.target() else { return false };
            let symbol = object.symbol_by_index(id).unwrap();
            symbol.is_undefined() && symbol.name().ok() == Some(PARSER)
        })
        .count();
    assert_eq!(dynamic_edges, 1, "only the shared dynamic parse site should remain");

    let image = PeFile64::parse(pe.as_slice()).unwrap();
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert_eq!(
        image.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI
    );
    let text = image.section_by_name(".text").unwrap();
    assert!(image.entry().checked_sub(text.address()).is_some_and(|off| off < text.size()));
    let raw_end = image.section_table().iter().filter_map(|row| {
        let size = u64::from(row.size_of_raw_data.get(LittleEndian));
        (size != 0).then(|| u64::from(row.pointer_to_raw_data.get(LittleEndian)) + size)
    }).max();
    assert_eq!(raw_end, Some(pe.len() as u64), "unexpected PE appended data");
    assert!(image.exports().unwrap().next().is_none());

    println!(
        "float64-text-win64-link/1 source={:x} obj={:x} pe={:x} runtime={}",
        Sha256::digest(source.as_bytes()),
        Sha256::digest(&coff),
        Sha256::digest(&pe),
        runtime_pins.join(",")
    );
}
