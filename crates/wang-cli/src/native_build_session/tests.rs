//! One in-process editor transcript, including actual self-links but no image launch.
use super::*;
use std::time::SystemTime;

const MANIFEST: &str = "[package]\nname='rebuild'\nversion='0.1.0'\nentry='main.wang'\n";
const FIRST: &str = "fn main() { Io.Println(7 as int32); }\n";
const SECOND: &str = "fn main() { Io.Println(9 as int32); }\n";
const BAD: &str = "fn main() { var count: int32 = \"check only\"; }\n";
const BUILD: &str = "{\"format\":\"wang-build-session/1\",\"op\":\"build\"}\n";
const QUIT: &str = "{\"format\":\"wang-build-session/1\",\"op\":\"quit\"}\n";
const IMAGE: &str = "rebuild.exe";

struct Tree(PathBuf);

impl Tree {
    fn new() -> Self {
        for slot in 0..128 {
            let path = std::env::temp_dir().join(format!("wang-native-rebuild-{}-{slot}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => {
                    let tree = Self(path);
                    fs::write(tree.0.join("wang.toml"), MANIFEST).unwrap();
                    fs::write(tree.0.join("main.wang"), FIRST).unwrap();
                    return tree;
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("cannot reserve owned rebuild tree: {error}"),
            }
        }
        panic!("could not reserve owned rebuild tree");
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        for path in ["product/rebuild.exe", "product/wang.pack.json", "main.wang", "wang.toml"] {
            let _ = fs::remove_file(self.0.join(path));
        }
        let _ = fs::remove_dir(self.0.join("product"));
        for leaf in ["incremental-explicit", "build"] {
            let dir = self.0.join(leaf);
            let _ = fs::remove_file(dir.join("sentinel.exe"));
            let _ = fs::remove_file(dir.join("sentinel.obj"));
            let _ = fs::remove_dir(dir.join(PACK));
            let _ = fs::remove_dir(dir);
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Observed {
    image: Vec<u8>,
    pack: Vec<u8>,
    image_modified: SystemTime,
    pack_modified: SystemTime,
}

impl Observed {
    fn read(root: &Path) -> Self {
        let dir = root.join("product");
        let entries = fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().file_name()).collect::<BTreeSet<_>>();
        assert_eq!(entries, BTreeSet::from([OsString::from(IMAGE), OsString::from(PACK)]));
        let image = dir.join(IMAGE);
        let pack = dir.join(PACK);
        Self {
            image: fs::read(&image).unwrap(), pack: fs::read(&pack).unwrap(),
            image_modified: fs::metadata(image).unwrap().modified().unwrap(),
            pack_modified: fs::metadata(pack).unwrap().modified().unwrap(),
        }
    }

    fn assert_pe_and_pack(&self) {
        assert!(self.image.len() > 128 && &self.image[..2] == b"MZ");
        let pe = u32::from_le_bytes(self.image[60..64].try_into().unwrap()) as usize;
        assert!(pe >= 64 && pe <= self.image.len() - 26);
        assert_eq!(&self.image[pe..pe + 4], b"PE\0\0");
        assert_eq!(&self.image[pe + 4..pe + 6], &0x8664u16.to_le_bytes());
        assert_eq!(&self.image[pe + 24..pe + 26], &0x020bu16.to_le_bytes());
        let doc: serde_json::Value = serde_json::from_slice(&self.pack).unwrap();
        assert_eq!(doc["format"], "wang-pack/1");
        assert_eq!(doc["package"], "rebuild");
        assert_eq!(doc["mode"], "server");
        assert_eq!(doc["target"], "bin-aot");
        assert_eq!(doc["source_files"], 1);
        assert!(doc["retention"].is_object());
    }
}

struct Editor<'a> {
    root: &'a Path,
    transcript: Vec<u8>,
    results: Vec<Observed>,
}

impl Write for Editor<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> { self.transcript.write(bytes) }

    fn flush(&mut self) -> io::Result<()> {
        self.results.push(Observed::read(self.root));
        match self.results.len() {
            2 => fs::write(self.root.join("main.wang"), SECOND),
            3 => fs::write(self.root.join("main.wang"), BAD),
            4 => fs::write(self.root.join("main.wang"), FIRST),
            _ => Ok(()),
        }
    }
}

#[test]
fn incremental_pack_slot_refuses_before_opening_cache_or_entering_lifecycle() {
    let tree = Tree::new();
    let explicit = tree.0.join("incremental-explicit");
    let default = tree.0.join("build");
    fs::create_dir(&explicit).unwrap();
    fs::create_dir(&default).unwrap();
    let mut starts = 0;
    for (requested, occupied, other) in [
        (Some(explicit.as_path()), explicit.as_path(), default.as_path()),
        (None, default.as_path(), explicit.as_path()),
    ] {
        fs::create_dir(occupied.join(PACK)).unwrap();
        fs::write(occupied.join("sentinel.exe"), b"peer executable").unwrap();
        fs::write(occupied.join("sentinel.obj"), b"peer object").unwrap();
        let error = with_incremental_report_slot(&tree.0, requested, || {
            starts += 1;
            Err("test opener called".into())
        }).unwrap_err();
        assert!(error.starts_with("E_NATIVE_OUTPUT_SLOT: pack report is not a regular file:"), "{error}");
        assert_eq!(starts, 0);
        assert_eq!(fs::read(occupied.join("sentinel.exe")).unwrap(), b"peer executable");
        assert_eq!(fs::read(occupied.join("sentinel.obj")).unwrap(), b"peer object");
        assert!(occupied.join(PACK).is_dir());
        // An explicit valid slot ignores the occupied default slot, and
        // vice versa. The injected continuation can never open DPAPI.
        let alternate = if requested.is_some() { None } else { Some(other) };
        assert_eq!(with_incremental_report_slot(&tree.0, alternate, || {
            starts += 1;
            Ok(())
        }), Ok(()));
        assert_eq!(starts, 1);
        starts = 0;
        assert!(!other.join(PACK).exists());
        fs::remove_dir(occupied.join(PACK)).unwrap();
    }
}

#[test]
fn native_rebuild_reuses_checked_graph_and_links_without_running_images() {
    let tree = Tree::new();
    let mut session = Session::start(&tree.0, Some(Path::new("product")), None)
        .unwrap_or_else(|failure| panic!("{}", failure.message));
    assert!(!tree.0.join("product").exists());
    let frames = format!("{}{QUIT}{BUILD}", BUILD.repeat(4));
    let mut editor = Editor { root: &tree.0, transcript: Vec::new(), results: Vec::new() };
    assert_eq!(serve(&mut session, frames.as_bytes(), &mut editor).unwrap(), 1);
    assert_eq!(session.stage_attempts, 3, "typing refusal must not start a fourth link or publication");
    let docs: Vec<serde_json::Value> = std::str::from_utf8(&editor.transcript).unwrap().lines()
        .map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(docs.len(), 4);
    assert_eq!(editor.results.len(), 4);
    for (index, expected_reuse) in [false, true, false].into_iter().enumerate() {
        let product = &editor.results[index];
        let doc = &docs[index];
        product.assert_pe_and_pack();
        assert_eq!(doc["format"], FORMAT);
        assert_eq!(doc["ok"], true);
        assert_eq!(doc["checked_reused"], expected_reuse);
        assert_eq!(doc["executable"], "product/rebuild.exe");
        assert_eq!(doc["manifest"], "product/wang.pack.json");
        assert_eq!(doc["pe_sha256"], format!("{:x}", Sha256::digest(&product.image)));
        assert_eq!(doc["manifest_sha256"], format!("{:x}", Sha256::digest(&product.pack)));
    }
    assert_eq!(docs[3]["ok"], false);
    assert!(docs[3]["executable"].is_null());
    assert_eq!(docs[3]["diagnostics"][0]["code"], "E_NATIVE_BUILD_SESSION_CHECK");
    let details = &docs[3]["source_diagnostics"];
    assert_eq!(details["truncated"], false);
    let items = details["items"].as_array().unwrap();
    assert!(items.iter().any(|item| {
        let at = &item["location"];
        let start = at["start"].as_u64().unwrap_or(0) as usize;
        let end = at["end"].as_u64().unwrap_or(0) as usize;
        at["file"] == "main.wang" && item["message"] == "type mismatch"
            && BAD.get(start..end) == Some("\"check only\"")
    }), "{details}");
    assert!(docs[..3].iter().all(|doc| doc.get("source_diagnostics").is_none()));
    assert_eq!(editor.results[0].image, editor.results[1].image);
    assert_eq!(editor.results[0].pack, editor.results[1].pack);
    assert_ne!(editor.results[1].image, editor.results[2].image);
    assert_eq!(editor.results[2], editor.results[3]);
    assert_eq!(session.checker.check_stats().hits, 1);
    assert_eq!(fs::read_to_string(tree.0.join("main.wang")).unwrap(), FIRST);
    assert_eq!(fs::read_to_string(tree.0.join("wang.toml")).unwrap(), MANIFEST);
    let entries = fs::read_dir(&tree.0).unwrap().map(|entry| entry.unwrap().file_name()).collect::<BTreeSet<_>>();
    assert_eq!(entries, BTreeSet::from(["main.wang", "product", "wang.toml"].map(OsString::from)));
}

// A hostile process is not needed: ordinary read sharing can hold either
// incumbent path while withholding write and delete sharing on Windows.
fn deny_replacement(path: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
    fs::File::options().read(true).share_mode(FILE_SHARE_READ).open(path).unwrap()
}

fn replacement_source(root: &Path) {
    fs::write(root.join("main.wang"), "fn main() { Io.Println(22 as int32); }\n").unwrap();
    fs::write(root.join("wang.toml"), MANIFEST.replace("0.1.0", "0.2.0")).unwrap();
}

fn incumbent_session(root: &Path) -> Session {
    fs::write(root.join("main.wang"), "fn main() { Io.Println(11 as int32); }\n").unwrap();
    let mut session = Session::start(root, Some(Path::new("product")), None)
        .unwrap_or_else(|error| panic!("{}", error.message));
    session.rebuild().unwrap_or_else(|error| panic!("{}", error.message));
    session
}

fn assert_naturally_runs(path: &Path, exact: &[u8]) {
    let (exit, stdout, stderr) = crate::native_test::capture_native_fixture(path)
        .unwrap_or_else(|error| panic!("native publication fixture did not naturally retire: {error}"));
    assert_eq!(exit, 0);
    assert_eq!(stdout, exact);
    assert!(stderr.is_empty());
}

#[test]
fn native_rebuild_preserves_incumbent_pair_at_windows_publication_fences() {
    for named_blocker in [PACK, IMAGE] {
        let tree = Tree::new();
        let mut session = incumbent_session(&tree.0);
        let out = tree.0.join("product");
        let image = out.join(IMAGE);
        let pack = out.join(PACK);
        let before = Observed::read(&tree.0);
        before.assert_pe_and_pack();
        let original_report_handle_identity = observe_image(&pack).unwrap().unwrap().identity;
        let original_pe_handle_identity = observe_image(&image).unwrap().unwrap().identity;

        replacement_source(&tree.0);
        let blocker = deny_replacement(&out.join(named_blocker));
        let failure = session.rebuild().err().expect("held incumbent unexpectedly replaced");
        assert_eq!(failure.code, PUBLISH.code);
        assert_eq!(session.stage_attempts, 2, "the genuine replacement must reach publication");
        drop(blocker);

        let after = Observed::read(&tree.0); // also checks no stage remains
        assert_eq!(after.image, before.image, "rejected PE changed while {named_blocker} was held");
        assert_eq!(after.pack, before.pack, "report bytes were not restored for {named_blocker}");
        assert_eq!(observe_image(&pack).unwrap().unwrap().identity, original_report_handle_identity);
        assert_eq!(observe_image(&image).unwrap().unwrap().identity, original_pe_handle_identity);
        assert_eq!(session.rebuild().err().unwrap().code, PUBLISH.code);
        assert_eq!(session.stage_attempts, 2, "blocked session must not start another link");
        assert_naturally_runs(&image, b"11\n");
    }

    let tree = Tree::new();
    let mut session = incumbent_session(&tree.0);
    let before = Observed::read(&tree.0);
    fs::write(tree.0.join("main.wang"), BAD).unwrap();
    assert_eq!(session.rebuild().err().unwrap().code, CHECK.code);
    assert_eq!(session.stage_attempts, 1);
    assert_eq!(Observed::read(&tree.0), before);

    replacement_source(&tree.0);
    let committed = session.rebuild().unwrap_or_else(|error| panic!("{}", error.message));
    let after = Observed::read(&tree.0);
    assert_ne!(after.image, before.image);
    let report: serde_json::Value = serde_json::from_slice(&after.pack).unwrap();
    assert_eq!(report["package_version"], "0.2.0");
    assert_eq!(committed.published.manifest, format!("{:x}", Sha256::digest(&after.pack)));
    assert_eq!(committed.published.image, format!("{:x}", Sha256::digest(&after.image)));
    assert_naturally_runs(&tree.0.join("product").join(IMAGE), b"22\n");
}

#[test]
fn rejected_native_session_source_rows_remain_relative_redacted_and_bounded() {
    use wang_core::{Diagnostic, SourceFile, Span};

    let root = Path::new("private_workspace");
    let file = SourceFile::new(root.join("src").join("entry.wang"), "前🦀 name");
    let unrelated = SourceFile::new("other_context/secret.wang", "x");
    let external = Diagnostic::error(
        Some(unrelated), Span::new(0, 1), "private input outside admitted workspace",
    ).with_note("never serialize private notes");
    let valid = Diagnostic::error(
        Some(file.clone()), Span::new(8, 12), "type mismatch: private input",
    );
    let split = Diagnostic::error(Some(file), Span::new(4, 6), "invalid scalar split");
    let text = bounded_source_diagnostics(root, vec![valid, external, split]);
    let rows = text["items"].as_array().unwrap();
    assert_eq!(rows.iter().filter(|row| row["location"].is_null()).count(), 1);
    let locations: Vec<_> = rows.iter().filter(|row| !row["location"].is_null()).collect();
    let [located] = locations.as_slice() else { panic!("{rows:?}"); };
    assert_eq!(located["location"]["file"], "src/entry.wang");
    assert_eq!(located["location"]["start"], 8);
    assert_eq!(located["location"]["end"], 12);
    assert_eq!(located["message"], "type mismatch");
    let encoded = text.to_string();
    for private in ["private_workspace", "other_context", "secret.wang", "private input", "private notes"] {
        assert!(!encoded.contains(private));
    }

    let build_rows = |reverse| {
        let mut errors: Vec<_> = (0..32).map(|n| Diagnostic::error_code(
            None, Span::default(), &format!("E_TEST_{n:02}"), "local failure",
        )).collect();
        if reverse { errors.reverse(); }
        bounded_source_diagnostics(root, errors)
    };
    let bounded = build_rows(false);
    assert_eq!(bounded, build_rows(true));
    assert_eq!(bounded["truncated"], true);
    assert_eq!(bounded["items"].as_array().unwrap().len(), 16);
}
