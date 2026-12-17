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

#[test]
fn native_app_header_checks_exact_amd64_gui_contract_with_bounded_reads() {
    use object::pe::*;
    use std::io::Cursor;

    // A header-only stand-in exercises admission, not a link or launch.
    let mut bytes = [0u8; 200];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60..64].copy_from_slice(&64u32.to_le_bytes());
    bytes[64..68].copy_from_slice(b"PE\0\0");
    bytes[68..70].copy_from_slice(&IMAGE_FILE_MACHINE_AMD64.0.to_le_bytes());
    bytes[84..86].copy_from_slice(&112u16.to_le_bytes());
    bytes[86..88].copy_from_slice(&IMAGE_FILE_EXECUTABLE_IMAGE.0.to_le_bytes());
    bytes[88..90].copy_from_slice(&IMAGE_NT_OPTIONAL_HDR64_MAGIC.to_le_bytes());
    bytes[104..108].copy_from_slice(&0x1000u32.to_le_bytes());
    bytes[156..158].copy_from_slice(&IMAGE_SUBSYSTEM_WINDOWS_GUI.0.to_le_bytes());
    let check = |data: &[u8]| check_app_header(&mut Cursor::new(data), data.len() as u64);
    check(&bytes).unwrap();
    for (offset, refused) in [
        (68, IMAGE_FILE_MACHINE_ARM64.0),
        (84, 111),
        (86, IMAGE_FILE_EXECUTABLE_IMAGE.0 | IMAGE_FILE_DLL.0),
        (88, IMAGE_NT_OPTIONAL_HDR32_MAGIC),
        (104, 0),
        (156, IMAGE_SUBSYSTEM_WINDOWS_CUI.0),
    ] {
        let mut edited = bytes;
        edited[offset..offset + 2].copy_from_slice(&refused.to_le_bytes());
        assert!(check(&edited).is_err(), "unexpected admission at header offset {offset}");
    }
    assert!(check(&bytes[..199]).is_err());
}
