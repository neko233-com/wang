//! Link only the separately measured private typed-deadline C and stack objects.
//! The FOSHAN gate supplies the frozen digests after owning both compiler jobs.
//! An independent gate inspects and runs the resulting PE; this test does not.

use super::{coff, WindowsSubsystem};
use object::{
    Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol, SectionKind,
};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Read,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

const FIXTURE_OBJ: &str = "private_typed_deadline_custody_runtime.obj";
const STACK_OBJ: &str = "private_typed_deadline_custody_chkstk.obj";
const PE_NAME: &str = "private_typed_deadline_custody.exe";
const MARKER: &[u8] = b"typed deadline custody: complete, cancel, range; exact worker and timer closes\n";
const OBJECT_LIMIT: u64 = 8 * 1024 * 1024;
const PE_LIMIT: u64 = 16 * 1024 * 1024;
const REPARSE_POINT: u32 = 0x400;

fn plain(path: &Path, directory: bool) {
    let meta = fs::symlink_metadata(path).unwrap();
    assert_eq!(meta.file_attributes() & REPARSE_POINT, 0, "{path:?}");
    assert!(if directory { meta.is_dir() } else { meta.is_file() }, "{path:?}");
}

fn case_dir() -> PathBuf {
    assert_eq!(env::var("COMPUTERNAME").as_deref().ok(), Some("FOSHAN"));
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
    let worktrees = manifest.ancestors().nth(3).unwrap();
    assert_eq!(worktrees.file_name().and_then(|p| p.to_str()), Some("worktrees"));
    let bank = worktrees.parent().unwrap().join("wang-foshan-receipts");
    plain(&bank, true);
    let bank = bank.canonicalize().unwrap();

    let supplied = PathBuf::from(env::var_os("WANG_TEST_TYPED_DEADLINE_CUSTODY_DIR").unwrap());
    assert!(supplied.is_absolute());
    plain(&supplied, true);
    let root = supplied.canonicalize().unwrap();
    assert_eq!(root.parent(), Some(bank.as_path()));
    let suffix = root.file_name().unwrap().to_str().unwrap()
        .strip_prefix("w137-typed-deadline-custody-c-").unwrap();
    assert!(!suffix.is_empty() && suffix.len() <= 64);
    assert!(suffix.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
    root
}

fn read_exact_file(dir: &Path, name: &str, limit: u64) -> Vec<u8> {
    let path = dir.join(name);
    plain(&path, false);
    assert_eq!(path.canonicalize().unwrap(), path);
    let mut bytes = Vec::new();
    fs::File::open(path).unwrap().take(limit + 1).read_to_end(&mut bytes).unwrap();
    assert!(!bytes.is_empty() && bytes.len() as u64 <= limit);
    bytes
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn input(dir: &Path, name: &str, pin: &str) -> (Vec<u8>, String) {
    let expected = env::var(pin).unwrap();
    assert_eq!(expected.len(), 64, "{pin}");
    assert!(expected.bytes().all(|b| b.is_ascii_hexdigit()), "{pin}");
    let bytes = read_exact_file(dir, name, OBJECT_LIMIT);
    let actual = sha(&bytes);
    assert!(actual.eq_ignore_ascii_case(&expected), "{name}: {actual} != {expected}");
    (bytes, actual)
}

fn amd64_coff(bytes: &[u8]) -> object::File<'_> {
    let image = object::File::parse(bytes).unwrap();
    assert_eq!(image.format(), BinaryFormat::Coff);
    assert_eq!(image.kind(), ObjectKind::Relocatable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    image
}

fn require_role(images: &[object::File<'_>; 2], name: &str, owner: usize) {
    let mut count = 0;
    for (i, image) in images.iter().enumerate() {
        for symbol in image.symbols().filter(|s| s.is_definition() && s.name().ok() == Some(name)) {
            assert_eq!(i, owner, "wrong input role for {name}");
            assert!(symbol.is_global() && !symbol.is_weak(), "{name} is not strong");
            let section = image.section_by_index(symbol.section_index().unwrap()).unwrap();
            assert_eq!(section.kind(), SectionKind::Text, "not a code definition: {name}");
            assert!(section.size() > 0);
            count += 1;
        }
    }
    assert_eq!(count, 1, "missing or duplicate definition for {name}");
}

#[test]
#[ignore = "requires the separately measured private typed-deadline C and stack objects"]
fn self_link_private_typed_deadline_custody_probe() {
    let root = case_dir();
    let (fixture, fixture_sha) = input(&root, FIXTURE_OBJ, "WANG_TEST_TYPED_DEADLINE_CUSTODY_FIXTURE_SHA256");
    let (stack, stack_sha) = input(&root, STACK_OBJ, "WANG_TEST_TYPED_DEADLINE_CUSTODY_STACK_SHA256");
    assert_ne!(fixture_sha, stack_sha);
    let images = [amd64_coff(&fixture), amd64_coff(&stack)];
    for name in ["main", "mainCRTStartup", "wang_task_cancel"] {
        require_role(&images, name, 0);
    }
    for name in ["__chkstk", "_chkstk"] {
        require_role(&images, name, 1);
    }
    assert!(fixture.windows(MARKER.len()).any(|word| word == MARKER));
    assert!(!stack.windows(MARKER.len()).any(|word| word == MARKER));

    // The linker's file API can overwrite. Reserve a new directory beneath
    // this exact receipt; never reuse the location of a prior attempt.
    let output = root.join("linked-typed-deadline-custody");
    fs::create_dir(&output).unwrap();
    plain(&output, true);
    assert_eq!(output.canonicalize().unwrap(), output);
    coff::link_pe32plus(&[&fixture, &stack], &output.join(PE_NAME), WindowsSubsystem::Console).unwrap();

    let pe = read_exact_file(&output, PE_NAME, PE_LIMIT);
    let image = object::File::parse(&*pe).unwrap();
    assert_eq!(image.format(), BinaryFormat::Pe);
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert!(image.is_64() && image.entry() > image.relative_address_base());
    println!("typed-deadline-custody-link/1 fixture={fixture_sha} stack={stack_sha} pe={}", sha(&pe));
}
