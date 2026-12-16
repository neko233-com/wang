//! Link only the private Win64 ordinary-worker retirement observation probe.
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
    qualified_case_dir("WANG_TEST_ORDINARY_RETIRE_DIR", "w98-ordinary-retirement-c-")
}

fn qualified_case_dir(env_key: &str, prefix: &str) -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
    let worktrees = manifest.ancestors().nth(3).unwrap();
    assert_eq!(worktrees.file_name().and_then(|name| name.to_str()), Some("worktrees"));

    let receipts = worktrees.parent().unwrap().join("wang-foshan-receipts");
    plain(&receipts, true);
    let receipts = receipts.canonicalize().unwrap();

    let supplied = PathBuf::from(env::var_os(env_key).unwrap());
    assert!(supplied.is_absolute());
    plain(&supplied, true);
    let root = supplied.canonicalize().unwrap();
    assert_eq!(root.parent(), Some(receipts.as_path()));
    let name = root.file_name().unwrap().to_str().unwrap();
    let scope = name.strip_prefix(prefix).unwrap();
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
#[ignore = "links only independently measured private ordinary-worker COFF inputs"]
fn self_link_private_ordinary_worker_retire_probe() {
    let root = case_dir();
    let (probe, probe_sha) = input(
        &root,
        "private_ordinary_worker_retire_runtime.obj",
        "WANG_TEST_ORDINARY_RETIRE_PROBE_SHA256",
    );
    let (stack, stack_sha) = input(
        &root,
        "private_ordinary_worker_retire_chkstk.obj",
        "WANG_TEST_ORDINARY_RETIRE_STACK_SHA256",
    );
    let objects = [relocatable(&probe), relocatable(&stack)];
    for entry in ["main", "mainCRTStartup"] {
        require_definition(&objects, entry, 0);
    }
    require_definition(&objects, "__chkstk", 1);

    // The in-tree linker's file API can overwrite. Reserve a new directory
    // under the already qualified private receipt, not a pre-existing PE.
    let out = root.join("linked");
    fs::create_dir(&out).unwrap();
    plain(&out, true);
    assert_eq!(out.canonicalize().unwrap(), out);
    let name = "private_ordinary_worker_retire.exe";
    coff::link_pe32plus(&[&probe, &stack], &out.join(name), WindowsSubsystem::Console).unwrap();

    let pe = read_regular(&out, name, PE_LIMIT);
    let image = object::File::parse(&*pe).unwrap();
    assert_eq!(image.format(), BinaryFormat::Pe);
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert!(image.is_64() && image.entry() > image.relative_address_base());
    let required = ["ReadFile", "GetThreadId", "WaitForSingleObject", "CloseHandle"];
    let mut occurrences = [0; 4];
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
    assert_eq!(occurrences, [1; 4], "unexpected retirement import counts");
    println!("ordinary-worker-retirement-link/1 probe={probe_sha} stack={stack_sha} pe={}", sha(&pe));
}

#[test]
#[ignore = "links only approved, independently measured Win64 typed runtime fixture objects"]
fn self_link_private_typed_i32_runtime_probe() {
    // The fixture includes runtime.c. It is the typed FS provider, not an
    // extra probe to link alongside the shipping runtime (duplicate symbols).
    let root = qualified_case_dir("WANG_TEST_TYPED_I32_DIR", "w104-typed-i32-runtime-c-");
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
    for (dir, name, want) in [
        ("src", "runtime.c", "1a4b34de5347be9d040801b46d27266b89cdd8dbf09829464cd3ce937f258eb7"),
        ("src", "chkstk.asm", "c58a91f3fe8c0fc901db86482a827e9f3ebe6f3602ff179c6cce11f7bd05ba60"),
        ("tests/fixtures", "private_typed_i32_runtime.c",
            "472ca3ecdb00005df5ea55e50ede15e3b884ba89d70679ff3bdcdcc9e49bb41e"),
    ] {
        assert_eq!(sha(&read_regular(&manifest.join(dir), name, OBJECT_LIMIT)), want,
            "typed runtime fixture source drift: {name}");
    }
    let (stack, stack_sha) = input(&root, "private_typed_i32_chkstk.obj", "WANG_TEST_TYPED_I32_STACK_SHA256");
    let (combined, combined_sha) = input(&root, "private_typed_i32_combined.obj",
        "WANG_TEST_TYPED_I32_COMBINED_SHA256");
    let objects = [relocatable(&stack), relocatable(&combined)];
    require_definition(&objects, "__chkstk", 0);
    for name in ["main", "wang_typed_mainCRTStartup", "wang_task_i32_root_enter",
        "wang_task_i32_submit", "wang_task_i32_observe", "wang_task_i32_fail"] {
        require_definition(&objects, name, 1);
    }

    let out = root.join("linked");
    fs::create_dir(&out).unwrap();
    plain(&out, true);
    assert_eq!(out.canonicalize().unwrap(), out);
    let name = "private_typed_i32_runtime.exe";
    coff::link_typed_pe32plus(&[&stack, &combined], &out.join(name)).unwrap();

    let pe = read_regular(&out, name, PE_LIMIT);
    let image = object::File::parse(&*pe).unwrap();
    assert_eq!(image.format(), BinaryFormat::Pe);
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert!(image.is_64() && image.entry() > image.relative_address_base());
    assert!(image.sections().any(|section| section.kind() == SectionKind::Text
        && image.entry().checked_sub(section.address()).is_some_and(|off| off < section.size())));
    let required = ["ReadFile", "GetCurrentThreadId", "CreateThread", "WaitForSingleObject",
        "CloseHandle", "GetTickCount64", "ExitProcess"];
    let mut counts = [0; 7];
    let mut actual = Vec::new();
    for import in image.imports().unwrap() {
        let import = import.unwrap();
        let dll = std::str::from_utf8(import.library()).unwrap().to_ascii_lowercase();
        let name = std::str::from_utf8(import.name().into_name().unwrap()).unwrap();
        actual.push(format!("{dll}!{name}"));
        for (i, expected) in required.iter().enumerate() {
            if name == *expected {
                assert_eq!(dll, "kernel32.dll");
                counts[i] += 1;
            }
        }
    }
    assert_eq!(counts, [1; 7]);
    actual.sort_unstable();
    assert!(actual.windows(2).all(|pair| pair[0] != pair[1]));
    println!("typed-i32-runtime-link/1 stack={stack_sha} combined={combined_sha} pe={} imports={}",
        sha(&pe), actual.join(","));
}

// New independent native quarantine gate. The immutable W98 and W104
// fixtures above retain their original names, source pins and evidence.
const QUARANTINE_SOURCE_LF_PINS: &[(&str, &str)] = &[
    ("src/runtime.c", "43b253b80be1e60ca60b2619e943ce5acb0469495d05fb04e416a6f0e7ed9cca"),
    ("src/ordinary_worker_retire_fs.inc", "6f4a867a09f376b121e7f173cb1d435dbee3849380e849792cb3a49ba71318bc"),
    ("src/resume_worker_retire_fs.inc", "3ef72a4bb6c885a2573ae6c863d96b955520b7574b2cbc477b7a15ddc6b439a5"),
    ("src/deadline_runtime_fs.inc", "dbecf76fc135b6e6ed8164c05de3e6de1996593c49add4fcd109139851fedc34"),
    ("src/deadline_queue.inc", "d9e68faff2bde64f7744b1487f56d555e6ad2e58198f8bad4921251635f6d17e"),
    ("src/local_io_fs.inc", "8e3bfed6035f98ac6c7f3b265372fa6b9e5ff944c3505675f9c4ca58ea657af9"),
    ("src/clock_us.h", "54210eb737672b5c302f0217e482feed8855a15c161a6baf1c2ec20fa1feca5e"),
    ("src/plugin_windows.inc", "d6e0dbe3340f444e234bc79d38bee7839da3da8d965c9a9ba39041665fd56f85"),
    ("src/chkstk.asm", "7357827cc15c8057d97edb5c6327f0e44da4e3385e7dc1598119a276e8e6e902"),
    ("tests/fixtures/private_ordinary_worker_retire_runtime.c", "c13357f63e1830c394d4a9ab64962348c64d8c8630b4e3aa6698f39e948d28f8"),
];

fn quarantine_sources(manifest: &Path) -> String {
    // Exact receipt bytes can differ between Windows checkouts due to
    // CRLF. Check the immutable source after *only* CRLF→LF conversion.
    // Separately bind raw bytes to the external pre-compile receipt.
    let mut aggregate = Sha256::new();
    for &(relative, want_lf) in QUARANTINE_SOURCE_LF_PINS {
        let relative_path = Path::new(relative);
        let parent = manifest.join(relative_path.parent().unwrap());
        let name = relative_path.file_name().unwrap().to_str().unwrap();
        let bytes = read_regular(&parent, name, OBJECT_LIMIT);
        let text = std::str::from_utf8(&bytes).unwrap();
        assert_eq!(sha(text.replace("\r\n", "\n").as_bytes()), want_lf, "source drift: {relative}");
        aggregate.update((relative.len() as u64).to_le_bytes());
        aggregate.update(relative.as_bytes());
        aggregate.update((bytes.len() as u64).to_le_bytes());
        aggregate.update(&bytes);
    }
    format!("{:x}", aggregate.finalize())
}

#[test]
#[ignore = "links only separately compiled and independently measured W108 quarantine COFF"]
fn self_link_private_ordinary_worker_quarantine_probe() {
    let root = qualified_case_dir("WANG_TEST_ORDINARY_QUARANTINE_DIR", "w108-ordinary-quarantine-c-");
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
    let delivered_sources = env::var("WANG_TEST_ORDINARY_QUARANTINE_SOURCES_SHA256").unwrap();
    let actual_sources = quarantine_sources(&manifest);
    assert!(actual_sources.eq_ignore_ascii_case(&delivered_sources), "raw precompile source receipt drift");
    let (probe, probe_sha) = input(
        &root, "private_ordinary_quarantine_runtime.obj", "WANG_TEST_ORDINARY_QUARANTINE_PROBE_SHA256",
    );
    let (stack, stack_sha) = input(
        &root, "private_ordinary_quarantine_chkstk.obj", "WANG_TEST_ORDINARY_QUARANTINE_STACK_SHA256",
    );
    let objects = [relocatable(&probe), relocatable(&stack)];
    for name in ["main", "mainCRTStartup", "wang_task_join", "wang_task_spawn", "wang_task_spawn_detached"] {
        require_definition(&objects, name, 0);
    }
    require_definition(&objects, "__chkstk", 1);

    let out = root.join("linked");
    fs::create_dir(&out).unwrap();
    plain(&out, true);
    assert_eq!(out.canonicalize().unwrap(), out);
    let file = "private_ordinary_quarantine.exe";
    coff::link_pe32plus(&[&probe, &stack], &out.join(file), WindowsSubsystem::Console).unwrap();

    let bytes = read_regular(&out, file, PE_LIMIT);
    let image = object::File::parse(&*bytes).unwrap();
    assert_eq!(image.format(), BinaryFormat::Pe);
    assert_eq!(image.kind(), ObjectKind::Executable);
    assert_eq!(image.architecture(), Architecture::X86_64);
    assert!(image.is_64() && image.sections().any(|section| section.kind() == SectionKind::Text
        && image.entry().checked_sub(section.address()).is_some_and(|off| off < section.size())));
    let required = [
        "ReadFile", "GetEnvironmentVariableA", "CreateEventA", "CreateThread", "GetThreadId",
        "WaitForSingleObject", "CloseHandle", "ExitProcess",
    ];
    let mut counts = [0; 8];
    for import in image.imports().unwrap() {
        let import = import.unwrap();
        let name = import.name().into_name().unwrap();
        for (i, required) in required.iter().enumerate() {
            if name == required.as_bytes() {
                assert!(import.library().eq_ignore_ascii_case(b"kernel32.dll"));
                counts[i] += 1;
            }
        }
    }
    assert_eq!(counts, [1; 8]);
    assert_eq!(quarantine_sources(&manifest), actual_sources, "sources changed during linking");
    println!("ordinary-worker-quarantine-link/1 sources={actual_sources} probe={probe_sha} stack={stack_sha} pe={}",
        sha(&bytes));
}
