//! Link only the private Win64 resume-worker retirement observation probe.
//! The owning gate independently measures both object files and, separately,
//! owns any execution of the emitted PE. This test starts no process.

use super::{coff, WindowsSubsystem};
use object::{
    Architecture, BinaryFormat, Object, ObjectKind, ObjectSection, ObjectSymbol, SectionKind,
};
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const REPARSE_POINT: u32 = 0x400; // FILE_ATTRIBUTE_REPARSE_POINT
const OBJECT_LIMIT: u64 = 8 * 1024 * 1024;
const PE_LIMIT: u64 = 16 * 1024 * 1024;

fn plain(path: &Path, directory: bool) {
    use std::os::windows::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).unwrap();
    assert_eq!(meta.file_attributes() & REPARSE_POINT, 0);
    assert!(if directory { meta.is_dir() } else { meta.is_file() });
}

fn case_dir() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
    let worktrees = manifest.ancestors().nth(3).unwrap();
    assert_eq!(worktrees.file_name().and_then(|name| name.to_str()), Some("worktrees"));

    let receipts = worktrees.parent().unwrap().join("wang-foshan-receipts");
    plain(&receipts, true);
    let receipts = receipts.canonicalize().unwrap();

    let supplied = PathBuf::from(env::var_os("WANG_TEST_RESUME_RETIRE_DIR").unwrap());
    assert!(supplied.is_absolute());
    plain(&supplied, true);
    let root = supplied.canonicalize().unwrap();
    assert_eq!(root.parent(), Some(receipts.as_path()));
    let name = root.file_name().unwrap().to_str().unwrap();
    let scope = name.strip_prefix("w99-resume-retirement-c-").unwrap();
    assert!(!scope.is_empty() && scope.len() <= 64);
    assert!(scope
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'));
    root
}

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn read_regular(dir: &Path, name: &str, limit: u64) -> Vec<u8> {
    let path = dir.join(name);
    plain(&path, false);
    assert_eq!(path.canonicalize().unwrap(), path);
    let mut bytes = Vec::new();
    fs::File::open(path)
        .unwrap()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(!bytes.is_empty() && bytes.len() as u64 <= limit);
    bytes
}

fn input(dir: &Path, name: &str, pin: &str) -> (Vec<u8>, String) {
    let want = env::var(pin).unwrap();
    assert_eq!(want.len(), 64);
    assert!(want.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let bytes = read_regular(dir, name, OBJECT_LIMIT);
    let actual = sha(&bytes);
    assert!(actual.eq_ignore_ascii_case(&want));
    (bytes, actual)
}

fn relocatable(bytes: &[u8]) -> object::File<'_> {
    let obj = object::File::parse(bytes).unwrap();
    assert_eq!(obj.format(), BinaryFormat::Coff);
    assert_eq!(obj.kind(), ObjectKind::Relocatable);
    assert_eq!(obj.architecture(), Architecture::X86_64);
    obj
}

fn require_definition(images: &[object::File<'_>], name: &str, owner: usize) {
    let mut count = 0;
    for (index, image) in images.iter().enumerate() {
        for sym in image.symbols().filter(|s| s.is_definition() && s.name().ok() == Some(name)) {
            assert_eq!(index, owner, "wrong owner for {name}");
            assert!(sym.is_global() && !sym.is_weak(), "not a strong global {name}");
            let text = image.section_by_index(sym.section_index().unwrap()).unwrap();
            assert_eq!(text.kind(), SectionKind::Text);
            assert!(text.size() > 0);
            count += 1;
        }
    }
    assert_eq!(count, 1, "expected one definition of {name}");
}

#[test]
#[ignore = "links only independently measured private resume-worker COFF inputs"]
fn self_link_private_resume_worker_retire_probe() {
    let root = case_dir();
    let (probe, probe_sha) = input(
        &root,
        "private_resume_worker_retire_runtime.obj",
        "WANG_TEST_RESUME_RETIRE_PROBE_SHA256",
    );
    let (stack, stack_sha) = input(
        &root,
        "private_resume_worker_retire_chkstk.obj",
        "WANG_TEST_RESUME_RETIRE_STACK_SHA256",
    );
    let objects = [relocatable(&probe), relocatable(&stack)];
    for entry in ["main", "mainCRTStartup", "wang_task_spawn_resumable", "wang_task_drain"] {
        require_definition(&objects, entry, 0);
    }
    require_definition(&objects, "__chkstk", 1);

    // The in-tree linker's file API can overwrite. Reserve a new directory
    // under the already qualified private receipt, not a pre-existing PE.
    let out = root.join("linked");
    fs::create_dir(&out).unwrap();
    plain(&out, true);
    assert_eq!(out.canonicalize().unwrap(), out);
    let name = "private_resume_worker_retire.exe";
    coff::link_pe32plus(&[&probe, &stack], &out.join(name), WindowsSubsystem::Console).unwrap();

    let pe = read_regular(&out, name, PE_LIMIT);
    let image = object::File::parse(&*pe).unwrap();
    assert_eq!(image.format(), BinaryFormat::Pe);
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert!(image.is_64() && image.entry() > image.relative_address_base());
    let required = [
        "ReadFile",
        "GetThreadId",
        "GetCurrentThreadId",
        "WaitForSingleObject",
        "CloseHandle",
        "CreateThread",
    ];
    let mut occurrences = [0; 6];
    for import in image.imports().unwrap() {
        let import = import.unwrap();
        if import.library().eq_ignore_ascii_case(b"kernel32.dll") {
            for (index, name) in required.iter().enumerate() {
                if import.name().into_name() == Some(name.as_bytes()) {
                    occurrences[index] += 1;
                }
            }
        }
    }
    assert_eq!(occurrences, [1; 6], "unexpected retirement import counts");
    println!("resume-worker-retirement-link/1 probe={probe_sha} stack={stack_sha} pe={}", sha(&pe));
}
