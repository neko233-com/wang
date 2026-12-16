//! Opt-in link-only fixture. The two measured PEs run in different owned
//! jobs outside this test. Nothing in this module starts a subprocess.

use super::{embedded_asset, RUNTIME_LOG_PREFIX, RUNTIME_SYNC_PREFIX, RUNTIME_TYPES_PREFIX,
    RUNTIME_X64_WIN_PREFIX};
use object::{read::pe::PeFile64, Architecture, BinaryFormat, LittleEndian, Object, ObjectKind,
    ObjectSection, ObjectSymbol, SymbolScope};
use sha2::{Digest, Sha256};
use std::{env, fs, io::Read, os::windows::fs::MetadataExt, path::{Path, PathBuf}};

const SOURCE: &str = include_str!("../../../../tests/fixtures/private-symbol-public-parity.wang");
const MAX_ARTIFACT_BYTES: u64 = 8 * 1024 * 1024;
const OLD: &str = "wang_m0__game_rule";
const NEW: &str = "__wang_local_v1_00000000";

fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

fn plain_dir(path: &Path) {
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(path.is_absolute() && meta.is_dir() && meta.file_attributes() & 0x400 == 0);
}

fn artifact(path: &Path, dir: &Path, remaining: &mut u64) -> Vec<u8> {
    assert_eq!(path.parent(), Some(dir));
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.is_file() && meta.file_attributes() & 0x400 == 0);
    let len = meta.len();
    assert!(len != 0 && len <= *remaining, "combined linked fixture budget exceeded");
    let file = fs::File::open(path).unwrap();
    assert_eq!(file.metadata().unwrap().len(), len);
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(len + 1).read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len() as u64, len);
    *remaining -= len;
    bytes
}

fn closed_output_set(dir: &Path, obj: &Path, pe: &Path) {
    let mut paths = fs::read_dir(dir).unwrap().take(3).map(|entry| entry.unwrap().path()).collect::<Vec<_>>();
    let mut expected = vec![obj.to_owned(), pe.to_owned()];
    paths.sort_unstable();
    expected.sort_unstable();
    assert_eq!(paths, expected, "unexpected output, cache, bundle, or symbol map");
}

fn check_coff(code: &[u8], opted: bool) {
    let obj = object::File::parse(code).unwrap();
    assert_eq!(obj.format(), BinaryFormat::Coff);
    assert_eq!(obj.kind(), ObjectKind::Relocatable);
    assert_eq!(obj.architecture(), Architecture::X86_64);
    let (present, absent) = if opted { (NEW, OLD) } else { (OLD, NEW) };
    let locals = obj.symbols().filter(|symbol| symbol.name().ok() == Some(present)).collect::<Vec<_>>();
    assert_eq!(locals.len(), 1);
    assert!(locals[0].is_definition() && locals[0].scope() == SymbolScope::Compilation);
    assert!(!obj.symbols().any(|symbol| symbol.name().ok() == Some(absent)));
    for name in ["main", "wang_m0__score"] {
        assert!(obj.symbols().any(|symbol| symbol.name().ok() == Some(name)
            && symbol.is_definition() && symbol.is_global()), "{name}");
    }
}

#[derive(Debug, Eq, PartialEq)]
struct PublicImage {
    entry_rva: u64,
    imports: Vec<(Vec<u8>, Vec<u8>)>,
}

fn check_image(pe: &[u8]) -> PublicImage {
    let image = PeFile64::parse(pe).unwrap();
    assert_eq!(object::File::parse(pe).unwrap().format(), BinaryFormat::Pe);
    assert!(image.is_64());
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert_eq!(image.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI);
    let text = image.section_by_name(".text").unwrap();
    assert!(image.entry().checked_sub(text.address()).is_some_and(|off| off < text.size()));
    let entry_rva = image.entry().checked_sub(image.relative_address_base()).unwrap();
    assert_ne!(entry_rva, 0);

    // Use actual aligned COFF raw section extents, not clipped virtual sizes.
    let raw_end = image.section_table().iter().filter_map(|section| {
        let size = u64::from(section.size_of_raw_data.get(LittleEndian));
        let start = u64::from(section.pointer_to_raw_data.get(LittleEndian));
        (size != 0).then_some(start + size)
    }).max();
    assert_eq!(raw_end, Some(pe.len() as u64), "unexpected appended data");
    assert!(image.exports().unwrap().next().is_none(), "unexpected PE export");

    let mut imports = image.imports().unwrap().map(|import| {
        let import = import.unwrap();
        assert!(import.library().eq_ignore_ascii_case(b"kernel32.dll"), "unexpected import DLL");
        let name = import.name().into_name().expect("unexpected ordinal import");
        (import.library().to_ascii_lowercase(), name.to_vec())
    }).collect::<Vec<_>>();
    imports.sort_unstable();
    for required in [b"WriteFile".as_slice(), b"ExitProcess".as_slice()] {
        assert!(imports.iter().any(|(_, name)| name.as_slice() == required));
    }
    PublicImage { entry_rva, imports }
}

#[test]
#[ignore = "writes exactly two measured linked images to owned scratch; never runs either PE"]
fn ordinary_win64_private_symbol_links_have_the_same_public_image_contract() {
    assert!(env::var_os("WANG_AOT_CC").is_none(), "hosted override is not this fixture");
    let parent = PathBuf::from(env::var_os("WANG_TEST_PRIVATE_SYMBOL_PARITY_DIR").unwrap());
    plain_dir(&parent);
    let root = parent.canonicalize().unwrap().join("private-symbol-parity-v1");
    fs::create_dir(&root).unwrap();
    let default_dir = root.join("default");
    let opt_in_dir = root.join("opt-in");
    fs::create_dir(&default_dir).unwrap();
    fs::create_dir(&opt_in_dir).unwrap();

    let build = crate::tests::in_memory_build(SOURCE);
    let ordinary = crate::build_bin_with_plan(&build, Some(&default_dir), false, None, false).unwrap();
    assert_eq!(ordinary.target, "x86_64-pc-windows-msvc");
    assert!(ordinary.pe_runtime.is_some());
    let opted = crate::build_bin_with_private_symbols(&build, Some(&opt_in_dir)).unwrap();
    let opted_obj = opted.with_extension("obj");
    closed_output_set(&default_dir, &ordinary.object, &ordinary.executable);
    closed_output_set(&opt_in_dir, &opted_obj, &opted);

    let mut remaining = MAX_ARTIFACT_BYTES;
    let default_obj = artifact(&ordinary.object, &default_dir, &mut remaining);
    let default_pe = artifact(&ordinary.executable, &default_dir, &mut remaining);
    let opt_in_obj = artifact(&opted_obj, &opt_in_dir, &mut remaining);
    let opt_in_pe = artifact(&opted, &opt_in_dir, &mut remaining);
    check_coff(&default_obj, false);
    check_coff(&opt_in_obj, true);
    assert_ne!(digest(&default_obj), digest(&opt_in_obj), "the products did not take different name policies");
    let default_image = check_image(&default_pe);
    let opt_in_image = check_image(&opt_in_pe);
    assert_eq!(default_image, opt_in_image);

    let roles = [RUNTIME_X64_WIN_PREFIX, RUNTIME_TYPES_PREFIX, RUNTIME_SYNC_PREFIX, RUNTIME_LOG_PREFIX];
    let [fs, types, sync, log] = roles.map(|role| digest(embedded_asset(role).expect("normal embedded role")));
    println!(concat!("private-symbol-win64-link/1 source={} default_obj={} default_pe={} ",
        "opt_in_obj={} opt_in_pe={} bytes={} entry_rva={} imports={} fs={} types={} sync={} log={}"),
        digest(SOURCE.as_bytes()), digest(&default_obj), digest(&default_pe), digest(&opt_in_obj),
        digest(&opt_in_pe), MAX_ARTIFACT_BYTES - remaining, default_image.entry_rva,
        default_image.imports.len(), fs, types, sync, log);
}
