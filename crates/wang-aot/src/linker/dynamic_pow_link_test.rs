//! Links the authored dynamic binary64 Pow fixture, but does not start it.

use super::{embedded_asset, RUNTIME_TYPES_PREFIX};
use object::{
    read::pe::PeFile64, Architecture, BinaryFormat, LittleEndian, Object, ObjectKind,
    ObjectSection, ObjectSymbol, RelocationTarget, SectionKind,
};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

const SOURCE: &str = include_str!("../../../../tests/fixtures/checked-dynamic-float64-pow.wang");
const MAX_ARTIFACT_BYTES: u64 = 8 * 1024 * 1024;
const TYPES_MARKER_PREFIX: &str = "wang_types_input_v1_";

pub(super) fn bounded_artifact(path: &Path, dir: &Path, left: &mut u64) -> Vec<u8> {
    assert_eq!(path.parent(), Some(dir));
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.is_file() && meta.file_attributes() & 0x400 == 0);
    let len = meta.len();
    assert!(
        len != 0 && len <= *left,
        "combined linked artifact budget exceeded"
    );
    let file = fs::File::open(path).unwrap();
    assert_eq!(file.metadata().unwrap().len(), len);
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(len + 1).read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len() as u64, len);
    *left -= len;
    bytes
}

#[test]
#[ignore = "links one ordinary Win64 Pow fixture in owned scratch; does not run it"]
fn checked_dynamic_float64_pow_links_one_ordinary_win64_image() {
    assert!(
        env::var_os("WANG_AOT_CC").is_none(),
        "hosted override is not this fixture"
    );
    let parent = PathBuf::from(env::var_os("WANG_TEST_DYNAMIC_POW_LINK_DIR").unwrap());
    let meta = fs::symlink_metadata(&parent).unwrap();
    assert!(parent.is_absolute() && meta.is_dir() && meta.file_attributes() & 0x400 == 0);
    let dir = parent.canonicalize().unwrap().join("linked-pow-v1");
    fs::create_dir(&dir).unwrap();

    // The build script checks this marker against the current ordered Types
    // inputs before embedding; report the actual symbol, not a fixed old hash.
    let types = embedded_asset(RUNTIME_TYPES_PREFIX).expect("normal Types role must be refreshed");
    let runtime = object::File::parse(types).unwrap();
    assert_eq!(runtime.format(), BinaryFormat::Coff);
    assert_eq!(runtime.kind(), ObjectKind::Relocatable);
    assert_eq!(runtime.architecture(), Architecture::X86_64);
    let markers = runtime
        .symbols()
        .filter_map(|symbol| {
            let name = symbol.name().ok()?;
            let suffix = name.strip_prefix(TYPES_MARKER_PREFIX)?;
            assert!(symbol.is_definition() && symbol.is_global() && !symbol.is_weak());
            assert_eq!(suffix.len(), 64);
            assert!(suffix
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')));
            Some(name)
        })
        .collect::<Vec<_>>();
    let [marker] = markers.as_slice() else {
        panic!("expected one normal Types source marker")
    };
    let pow = runtime
        .symbols()
        .find(|sym| {
            sym.is_definition()
                && sym.is_global()
                && !sym.is_weak()
                && sym.name().ok() == Some("wang_math_pow")
        })
        .expect("normal Types runtime must define the Pow fallback");
    assert_eq!(
        runtime
            .section_by_index(pow.section_index().unwrap())
            .unwrap()
            .kind(),
        SectionKind::Text
    );

    let build = crate::tests::in_memory_build(SOURCE);
    let compiled = crate::build_bin_with_plan(&build, Some(&dir), false, None, false).unwrap();
    assert_eq!(compiled.target, "x86_64-pc-windows-msvc");
    assert!(
        compiled.pe_runtime.is_some(),
        "ordinary in-tree linker was not selected"
    );

    let mut inventory = fs::read_dir(&dir)
        .unwrap()
        .take(3)
        .map(|row| row.unwrap().path())
        .collect::<Vec<_>>();
    let mut expected = vec![compiled.object.clone(), compiled.executable.clone()];
    inventory.sort_unstable();
    expected.sort_unstable();
    assert_eq!(inventory, expected, "unexpected linked artifact or sidecar");
    let mut left = MAX_ARTIFACT_BYTES;
    let coff = bounded_artifact(&compiled.object, &dir, &mut left);
    let pe = bounded_artifact(&compiled.executable, &dir, &mut left);

    let object = object::File::parse(coff.as_slice()).unwrap();
    assert_eq!(object.format(), BinaryFormat::Coff);
    assert_eq!(object.kind(), ObjectKind::Relocatable);
    assert_eq!(object.architecture(), Architecture::X86_64);
    let fallback_calls = object
        .sections()
        .filter(|s| s.kind() == SectionKind::Text)
        .flat_map(|s| s.relocations())
        .filter(|(_, relocation)| {
            let RelocationTarget::Symbol(id) = relocation.target() else {
                return false;
            };
            let sym = object.symbol_by_index(id).unwrap();
            sym.is_undefined() && sym.name().ok() == Some("wang_math_pow")
        })
        .count();
    assert_eq!(fallback_calls, 1);

    let image = PeFile64::parse(pe.as_slice()).unwrap();
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert_eq!(
        image
            .nt_headers()
            .optional_header
            .subsystem
            .get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI
    );
    let text = image.section_by_name(".text").unwrap();
    assert!(image
        .entry()
        .checked_sub(text.address())
        .is_some_and(|off| off < text.size()));
    let raw_end = image
        .section_table()
        .iter()
        .filter_map(|row| {
            let size = u64::from(row.size_of_raw_data.get(LittleEndian));
            (size != 0).then(|| u64::from(row.pointer_to_raw_data.get(LittleEndian)) + size)
        })
        .max();
    assert_eq!(
        raw_end,
        Some(pe.len() as u64),
        "unexpected PE appended data"
    );
    assert!(image.exports().unwrap().next().is_none());

    println!(
        "dynamic-pow-win64-link/1 source={:x} obj={:x} pe={:x} types={:x} marker={marker}",
        Sha256::digest(SOURCE.as_bytes()),
        Sha256::digest(&coff),
        Sha256::digest(&pe),
        Sha256::digest(types)
    );
}
