//! Link-only check for one independently qualified bare Win64 custody COFF.
//! The wrapper owns exact object provenance and any later executable run.

use super::{coff, WindowsSubsystem};
use object::read::pe::PeFile64;
use object::{
    Architecture, BinaryFormat, LittleEndian, Object, ObjectKind, ObjectSection, ObjectSymbol,
    SectionKind,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
};

const CASE: &str = "w99-direct-native-custody-link1";
const INPUT: &str = "parked-native-bare.obj";
const OUTPUT: &str = "parked-native-bare.exe";
const LIMIT: u64 = 1024 * 1024;
const EXTERNALS: [&[u8]; 5] = [
    b"ExitProcess",
    b"GetLastError",
    b"GetStdHandle",
    b"ReadFile",
    b"WriteFile",
];

fn private_case() -> PathBuf {
    let supplied = PathBuf::from(env::var_os("WANG_PRIVATE_DIRECT_NATIVE_CUSTODY_DIR").unwrap());
    assert!(supplied.is_absolute());
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
    let worktrees = manifest.ancestors().nth(3).unwrap();
    assert_eq!(worktrees.file_name().and_then(|n| n.to_str()), Some("worktrees"));
    let bank = worktrees.parent().unwrap().join("wang-foshan-receipts");
    let canon = supplied.canonicalize().unwrap();
    assert_eq!(canon, bank.join(CASE));
    for dir in supplied.ancestors() {
        let meta = fs::symlink_metadata(dir).unwrap();
        assert!(meta.is_dir() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0);
    }
    canon
}

fn read_held(dir: &Path, leaf: &str) -> (File, Vec<u8>) {
    let path = dir.join(leaf);
    let plain_file = |meta: &fs::Metadata| {
        assert!(meta.is_file() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0);
    };
    plain_file(&fs::symlink_metadata(&path).unwrap());
    assert_eq!(path.canonicalize().unwrap(), path);
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .unwrap();
    plain_file(&file.metadata().unwrap());
    let mut bytes = Vec::new();
    (&file).take(LIMIT + 1).read_to_end(&mut bytes).unwrap();
    assert!(!bytes.is_empty() && bytes.len() as u64 <= LIMIT);
    (file, bytes)
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn check_coff(bytes: &[u8], expected: &BTreeSet<&[u8]>) {
    let obj = object::File::parse(bytes).unwrap();
    assert_eq!(obj.format(), BinaryFormat::Coff);
    assert_eq!(obj.kind(), ObjectKind::Relocatable);
    assert_eq!(obj.architecture(), Architecture::X86_64);

    let mut entry = obj.symbols().filter(|s| {
        s.is_definition() && s.name_bytes().unwrap() == b"mainCRTStartup"
    });
    let symbol = entry.next().unwrap();
    assert!(entry.next().is_none() && symbol.is_global() && !symbol.is_weak());
    let text = obj.section_by_index(symbol.section_index().unwrap()).unwrap();
    assert_eq!(text.kind(), SectionKind::Text);
    assert!(text.size() != 0);

    let mut bare = BTreeSet::new();
    for symbol in obj.symbols().filter(|s| s.is_undefined()) {
        assert!(bare.insert(symbol.name_bytes().unwrap()), "duplicate bare external");
    }
    assert_eq!(&bare, expected, "expected only exact bare SDK declarations");
}

fn check_pe(bytes: &[u8], expected: &BTreeSet<&[u8]>) {
    let pe = PeFile64::parse(bytes).unwrap();
    assert_eq!(pe.kind(), ObjectKind::Executable);
    assert_eq!(pe.architecture(), Architecture::X86_64);
    assert_eq!(
        pe.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI,
    );
    let text = pe.section_by_name(".text").unwrap();
    assert!(text.kind() == SectionKind::Text);
    assert!(pe.entry() >= text.address());
    assert!(pe.entry() - text.address() < text.size());

    let mut names = BTreeSet::new();
    for import in pe.imports().unwrap() {
        let import = import.unwrap();
        assert!(import.library().eq_ignore_ascii_case(b"kernel32.dll") && !import.is_weak());
        assert!(names.insert(import.name().into_name().unwrap()), "duplicate named import");
    }
    assert_eq!(&names, expected);

    let table = pe.import_table().unwrap().unwrap();
    let mut descriptors = table.descriptors().unwrap();
    let descriptor = descriptors.next().unwrap().unwrap();
    assert!(descriptors.next().unwrap().is_none());
    let iat = pe.data_directory(object::pe::IMAGE_DIRECTORY_ENTRY_IAT).unwrap();
    let iat_rva = iat.virtual_address.get(LittleEndian);
    let lookup_rva = descriptor.original_first_thunk.get(LittleEndian);
    assert!(iat_rva != 0 && lookup_rva != 0 && iat_rva != lookup_rva);
    assert_eq!(descriptor.first_thunk.get(LittleEndian), iat_rva);
    let sections = pe.section_table();
    let iat_bytes = iat.data(bytes, &sections).unwrap();
    let lookup = sections.pe_data_at(bytes, lookup_rva).unwrap();
    let names_size = EXTERNALS.len() * 8;
    assert_eq!(iat_bytes.len(), names_size + 8);
    assert_eq!(iat_bytes, &lookup[..iat_bytes.len()]);
    assert!(iat_bytes[..names_size].chunks_exact(8).all(|slot| slot.iter().any(|&byte| byte != 0)));
    assert_eq!(&iat_bytes[names_size..], &[0; 8]);
}

#[test]
#[ignore = "links only one measured bare Win64 custody COFF; no executable launch"]
fn self_link_private_direct_native_custody_probe() {
    let case = private_case();
    let want = env::var("WANG_PRIVATE_DIRECT_NATIVE_CUSTODY_SHA256").unwrap();
    assert_eq!(want.len(), 64);
    assert!(want.bytes().all(|b| b.is_ascii_hexdigit()));
    let (input, obj) = read_held(&case, INPUT);
    let object_sha = sha(&obj);
    assert!(object_sha.eq_ignore_ascii_case(&want));
    let expected = BTreeSet::from(EXTERNALS);
    check_coff(&obj, &expected);

    // The linker writes a normal file; reserve fresh private staging first.
    // Publish the verified file with an atomic no-replace hard link on the
    // same private volume. No existing PE is opened for writing.
    let stage = case.join("link-work");
    fs::create_dir(&stage).unwrap();
    assert_eq!(stage.canonicalize().unwrap(), stage);
    coff::link_pe32plus(&[&obj], &stage.join(OUTPUT), WindowsSubsystem::Console).unwrap();
    let (stage_hold, bytes) = read_held(&stage, OUTPUT);
    check_pe(&bytes, &expected);
    let pe_sha = sha(&bytes);
    drop(stage_hold);

    let published = case.join("linked");
    fs::create_dir(&published).unwrap();
    assert_eq!(published.canonicalize().unwrap(), published);
    fs::hard_link(stage.join(OUTPUT), published.join(OUTPUT)).unwrap();
    let (published_hold, actual) = read_held(&published, OUTPUT);
    assert_eq!(sha(&actual), pe_sha);
    drop(published_hold);
    fs::remove_file(stage.join(OUTPUT)).unwrap();
    fs::remove_dir(stage).unwrap();
    drop(input);

    println!("direct-native-custody-link/1 object={object_sha} pe={pe_sha}");
}
