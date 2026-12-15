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
