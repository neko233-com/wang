//! Explicit source-only staging for the ordinary Win64 App C assay.
//! Not a CLI route, publisher attestation, or execution of any Wang program.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use sha2::{Digest, Sha256};
use std::{
    env, fs::{self, File, OpenOptions}, io::{Read, Seek, SeekFrom, Write},
    os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}},
    path::{Component, Path, PathBuf, Prefix},
};
use wang_core::{driver::build_sources, wanglib, Build};

const MAIN: &str = include_str!("../../../tests/fixtures/d07-client/main.wang");
const LOGIC: [(&str, &str); 3] = [
    ("app_a.wanglib", include_str!("../../../tests/fixtures/d07-client/logic-a.wang")),
    ("app_b.wanglib", include_str!("../../../tests/fixtures/d07-client/logic-b.wang")),
    ("app_rejected.wanglib", include_str!("fixtures/ordinary_app_rollback_logic.wang")),
];
const SOURCE_LIMIT: usize = 1024;
const ARCHIVE_LIMIT: usize = 4096;
const REPARSE_POINT: u32 = 0x400;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const SHARE_READ: u32 = 1;
const FIXED_DRIVE: u32 = 3;

#[link(name = "kernel32")]
extern "system" {
    fn GetDriveTypeW(root: *const u16) -> u32;
}

fn sha256(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hex = String::with_capacity(64);
    for octet in Sha256::digest(bytes) {
        write!(&mut hex, "{octet:02X}").unwrap();
    }
    hex
}

fn lower_identity(key: &str) -> String {
    let text = env::var(key).expect("runner must supply the approved Git identity");
    assert!(text.len() == 40 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "expected lowercase exact Git identity for {key}");
    text
}

fn hold_empty_root(root: &Path) -> Vec<File> {
    let mut components = root.components();
    let Some(Component::Prefix(prefix)) = components.next() else { panic!("use an absolute local output path") };
    let Prefix::Disk(drive) = prefix.kind() else { panic!("use a drive-letter output path") };
    assert_eq!(components.next(), Some(Component::RootDir));
    assert!(components.all(|part| matches!(part, Component::Normal(name)
        if name.encode_wide().all(|w| w != b':' as u16))), "noncanonical output component");
    assert!(root.parent().is_some(), "output must be an owned subdirectory");
    let drive_root = [u16::from(drive), u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: this stack buffer is the whole NUL-terminated drive root.
    assert_eq!(unsafe { GetDriveTypeW(drive_root.as_ptr()) }, FIXED_DRIVE, "not a fixed local drive");

    // Open outermost first and keep all handles. In-place reparse points and
    // rename/deletion via a different process are not admitted by these holds.
    let ancestors: Vec<_> = root.ancestors().collect();
    let mut held = Vec::with_capacity(ancestors.len());
    for path in ancestors.into_iter().rev() {
        let dir = OpenOptions::new().read(true).share_mode(SHARE_READ)
            .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT).open(path)
            .expect("hold the owned output directory and its exact ancestors");
        let metadata = dir.metadata().expect("held directory metadata");
        assert!(metadata.is_dir() && metadata.file_attributes() & REPARSE_POINT == 0,
            "output ancestry must consist of plain directories");
        held.push(dir);
    }
    let mut verbatim = std::ffi::OsString::from(r"\\?\");
    verbatim.push(root.as_os_str());
    assert_eq!(fs::canonicalize(root).unwrap().as_os_str(), verbatim.as_os_str(),
        "runner must provide the exact canonical spelling");
    assert!(fs::read_dir(root).unwrap().next().is_none(), "output is not empty");
    held
}

#[path = "fixtures/ordinary_app_restart_producer.rs"]
mod ordinary_app_restart_producer;

#[test]
#[ignore = "requires independently pinned authored inputs and an empty owned output directory"]
fn stage_exact_ordinary_app_archives() {
    let source = lower_identity("WANG_D07_APP_SOURCE");
    let tree = lower_identity("WANG_D07_APP_TREE");
    let expected = env::var("WANG_D07_APP_INPUT_SHA256").expect("runner must supply independent source hashes");
    let source_digests: Vec<_> = std::iter::once(MAIN).chain(LOGIC.iter().map(|(_, text)| *text))
        .map(|text| {
            assert!(!text.is_empty() && text.len() <= SOURCE_LIMIT);
            sha256(text.as_bytes())
        }).collect();
    assert_eq!(expected, source_digests.join(":"), "expected exactly main:A:B:rejected raw SHA-256 pins");

    let root = PathBuf::from(env::var_os("WANG_D07_APP_OUTPUT").expect("runner must provision an owned output"));
    let _held = hold_empty_root(&root);
    // Produce and bound all three images before the first filesystem write.
    // In-memory checked source only: no manifest discovery or runtime load.
    assert_eq!(env::current_dir().unwrap().canonicalize().unwrap(), root.canonicalize().unwrap(),
        "the runner must launch the fixture with the empty owned output as cwd");
    // Deliberately nonexistent virtual project. The ordinary encoder uses
    // the lexical prefix for these checked in-memory paths. Do not create
    // files under it or let an ambient checkout change the archive names.
    const VIRTUAL_ROOT: &str = "d07-app-fixture-virtual";
    const MAIN_PATH: &str = "d07-app-fixture-virtual/main.wang";
    const LOGIC_PATH: &str = "d07-app-fixture-virtual/logic.wang";
    let archives: Vec<_> = LOGIC.iter().map(|(leaf, logic)| {
        let program = build_sources(MAIN_PATH, &[
            (MAIN_PATH.into(), MAIN.into()), (LOGIC_PATH.into(), (*logic).into()),
        ]).expect("exact two-file ordinary App fixture must check");
        let build = Build::from_checked(program, PathBuf::from(VIRTUAL_ROOT), "d07-client", "1.0.0");
        let archive = wanglib::encode_for(&build, "app").expect("ordinary App encoding");
        assert!(!archive.is_empty() && archive.len() <= ARCHIVE_LIMIT);
        let decoded = wanglib::open_bytes_for_consumer(&archive,
            wanglib::ArchiveConsumer::Exact(wanglib::ArchiveTarget::App)).expect("ordinary ABI 2 App");
        assert_eq!(decoded.entry, "main.wang");
        assert!(decoded.policy.is_default());
        let modules = &decoded.program.modules;
        assert_eq!(modules.len(), 2);
        for (name, bytes) in [("main.wang", MAIN), ("logic.wang", *logic)] {
            assert!(modules.iter().any(|m| m.path == name && m.source.text == bytes && m.package_imports.is_empty()),
                "ordinary archive does not contain exact authored {name}");
        }
        (*leaf, sha256(&archive), archive)
    }).collect();
    for (index, (_, digest, _)) in archives.iter().enumerate() {
        assert!(archives[..index].iter().all(|(_, prior, _)| prior != digest), "distinct App images required");
    }
    assert!(fs::read_dir(&root).unwrap().next().is_none(), "output changed before staging");
    let mut owned = Vec::with_capacity(archives.len());
    for (leaf, _, archive) in &archives {
        let mut file = OpenOptions::new().read(true).write(true).create_new(true)
            .share_mode(SHARE_READ).custom_flags(OPEN_REPARSE_POINT)
            .open(root.join(leaf)).expect("create only the expected fresh archive leaf");
        file.write_all(archive).expect("stage bounded App archive");
        file.sync_all().expect("flush App archive");
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut readback = Vec::with_capacity(archive.len());
        (&mut file).take((ARCHIVE_LIMIT + 1) as u64).read_to_end(&mut readback).unwrap();
        assert_eq!(&readback, archive, "held physical readback must be byte-identical");
        owned.push(file);
    }
    let mut names: Vec<_> = fs::read_dir(&root).unwrap()
        .map(|entry| entry.unwrap().file_name()).collect();
    names.sort_unstable();
    let mut expected_names: Vec<_> = LOGIC.iter().map(|(leaf, _)| std::ffi::OsString::from(*leaf)).collect();
    expected_names.sort_unstable();
    assert_eq!(names, expected_names, "unexpected staging output");

    // Caller-supplied identities name the reviewed build; this receipt does
    // not establish them. The runner must independently bind artifact/source.
    println!("ordinary-app-fixture-producer/1 source={source} tree={tree} main_sha256={}",
        source_digests[0]);
    for ((leaf, digest, archive), input) in archives.iter().zip(&source_digests[1..]) {
        println!("ordinary-app-fixture-archive/1 name={leaf} bytes={} sha256={digest} logic_sha256={input}",
            archive.len());
    }
}
