//! Test the real final Windows rename step independently of an AOT link.
use super::*;

#[test]
fn native_release_publish_no_replace_preserves_an_owned_existing_destination() {
    let temp = std::env::temp_dir().canonicalize().unwrap();
    let path = (0..64).find_map(|slot| {
        let candidate = temp.join(format!("wang-rename-generation-{}-{slot}", std::process::id()));
        match fs::create_dir(&candidate) {
            Ok(()) => Some(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => None,
            Err(e) => panic!("cannot reserve private generation fixture: {e}"),
        }
    }).expect("no private late-collision fixture directory");
    let boundary = LocalWorkspaceRoot::open(&path).unwrap();
    let root = Directory::open(boundary.path(), false).unwrap();
    assert_eq!(root.path.parent(), Some(temp.as_path()));

    let final_path = boundary.admit_direct_child(Path::new("release-v1")).unwrap();
    let stage = Stage::reserve(&root, &boundary, "land").unwrap();
    // Stand-ins test the real final move, not the format or AOT backend.
    for (index, file) in stage.expected_paths().into_iter().enumerate() {
        fs::write(file, format!("new {index}")).unwrap();
    }
    fs::create_dir(&final_path).unwrap();
    let destinations = [
        final_path.join("land.exe"), final_path.join("land.obj"), final_path.join(PACK),
    ];
    for (index, file) in destinations.iter().enumerate() {
        fs::write(file, format!("old {index}")).unwrap();
    }
    assert!(stage.commit(&root, &final_path).is_err(), "already present destination must not be replaced");
    for (index, file) in destinations.iter().enumerate() {
        assert_eq!(fs::read_to_string(file).unwrap(), format!("old {index}"));
    }
    for (index, file) in stage.expected_paths().into_iter().enumerate() {
        assert_eq!(fs::read_to_string(file).unwrap(), format!("new {index}"));
    }
    let staged_path = stage.directory.path.clone();
    stage.cleanup(&root).unwrap();
    assert!(!staged_path.exists());
    root.check().unwrap();
    for file in destinations { fs::remove_file(file).unwrap(); }
    fs::remove_dir(final_path).unwrap();
    drop(root);
    fs::remove_dir(path).unwrap();
}
