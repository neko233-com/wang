//! One additional ignored producer for the ordinary App restart C assay.
//! It reuses the rollback producer's exact held scratch admission.
use super::*;

const PROGRAMS: [(&str, &str, &str); 2] = [
    ("restart-a.wanglib", "1.0.0", include_str!("ordinary_app_restart_a.wang")),
    ("restart-b.wanglib", "2.0.0", include_str!("ordinary_app_restart_b.wang")),
];

#[test]
#[ignore = "requires pinned App restart sources and an empty owned output directory"]
fn stage_exact_ordinary_app_restart_archives() {
    let source = lower_identity("WANG_D07_RESTART_SOURCE");
    let tree = lower_identity("WANG_D07_RESTART_TREE");
    let approved = env::var("WANG_D07_RESTART_INPUT_SHA256").expect("pin the exact A and B source bytes");
    let hashes: Vec<_> = PROGRAMS.iter().map(|(_, _, text)| {
        assert!(!text.is_empty() && text.len() <= SOURCE_LIMIT);
        sha256(text.as_bytes())
    }).collect();
    assert_eq!(approved, hashes.join(":"), "expected A:B raw source SHA-256");

    let root = PathBuf::from(env::var_os("WANG_D07_RESTART_OUTPUT").expect("provision empty owned output"));
    let _held = hold_empty_root(&root);
    assert_eq!(env::current_dir().unwrap().canonicalize().unwrap(), root.canonicalize().unwrap());
    let virtual_root = PathBuf::from("ordinary-app-restart-virtual");
    assert!(!virtual_root.exists(), "keep fixture source in memory only");
    let source_path = "ordinary-app-restart-virtual/main.wang";

    // Admit both full archives before creating either fixed output leaf.
    let images: Vec<_> = PROGRAMS.iter().map(|(name, version, text)| {
        let program = build_sources(source_path, &[(source_path.into(), (*text).into())])
            .expect("the independent ordinary App must check");
        let build = Build::from_checked(program, virtual_root.clone(), "d07-client-restart", *version);
        let archive = wanglib::encode_for(&build, "app").expect("ordinary ABI 2 App");
        assert!(!archive.is_empty() && archive.len() <= ARCHIVE_LIMIT);
        let opened = wanglib::open_bytes_for_consumer(&archive,
            wanglib::ArchiveConsumer::Exact(wanglib::ArchiveTarget::App)).unwrap();
        assert_eq!(opened.entry, "main.wang");
        assert!(opened.policy.is_default());
        assert_eq!(opened.program.modules.len(), 1);
        let module = &opened.program.modules[0];
        assert_eq!(module.path, "main.wang");
        assert_eq!(module.source.text, *text);
        assert!(module.package_imports.is_empty());
        (*name, sha256(&archive), archive)
    }).collect();
    assert_ne!(images[0].1, images[1].1);

    let mut held_images = Vec::with_capacity(2);
    for (name, _, archive) in &images {
        let mut file = OpenOptions::new().read(true).write(true).create_new(true)
            .share_mode(SHARE_READ).custom_flags(OPEN_REPARSE_POINT)
            .open(root.join(name)).unwrap();
        file.write_all(archive).unwrap();
        file.sync_all().unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut actual = Vec::new();
        (&mut file).take((ARCHIVE_LIMIT + 1) as u64).read_to_end(&mut actual).unwrap();
        assert_eq!(&actual, archive);
        held_images.push(file);
    }
    let mut leaves: Vec<_> = fs::read_dir(&root).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    leaves.sort_unstable();
    assert_eq!(leaves, [PROGRAMS[0].0, PROGRAMS[1].0].map(std::ffi::OsString::from));
    println!("ordinary-app-restart-producer/1 source={source} tree={tree}");
    for (index, (name, digest, archive)) in images.iter().enumerate() {
        println!("ordinary-app-restart-archive/1 name={name} bytes={} sha256={digest} source_sha256={}",
            archive.len(), hashes[index]);
    }
}
