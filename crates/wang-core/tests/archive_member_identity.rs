use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};
use wang_core::{
    driver::build_project,
    manifest::{Manifest, Project},
    wanglib::{self, EmbedArchiveOpenError, LibHeader},
    BufferHost, CheckedProject, Vm,
};

const LOCAL_STEP: &str = "pub fn step(state: int64) -> int64 { return state + 72; }";
const MAIN: &str = r#"import "./minstd" as local;
import minstd as stock;
fn main() -> int {
    Assert(local.step(1) == 73);
    Assert(stock.step(1) == 48271);
    return 71;
}
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..64 {
            let dir = std::env::temp_dir().join(format!(
                "wang-abi2-member-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("{err}"),
            }
        }
        panic!("no unused archive member fixture directory");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn encode(root: &Path, entry: &str) -> (Arc<CheckedProject>, Vec<u8>) {
    let project = Project {
        root: root.to_owned(),
        entry: root.join(entry),
        manifest: Manifest::synthetic("archive-member-identity", entry),
        single_file: true,
    };
    let build = build_project(&project, None).unwrap();
    let bytes = wanglib::encode_for(&build, "server").unwrap();
    (build.program, bytes)
}

fn execute(program: Arc<CheckedProject>) {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 71);
}

fn header_of(bytes: &[u8]) -> LibHeader {
    serde_json::from_slice(&bytes[b"WANGLIB\x01".len()..]).unwrap()
}

fn bytes_of(header: &LibHeader) -> Vec<u8> {
    let mut bytes = b"WANGLIB\x01".to_vec();
    bytes.extend(serde_json::to_vec(header).unwrap());
    bytes
}

fn natural_library(root: &Path) -> (Arc<CheckedProject>, Vec<u8>) {
    fs::write(root.join("minstd"), LOCAL_STEP).unwrap();
    fs::write(root.join("main.wang"), MAIN).unwrap();
    encode(root, "main.wang")
}

#[test]
fn ordinary_abi2_keeps_supplied_entry_and_quoted_member_distinct_from_stock() {
    let root = Scratch::new();
    let (direct, bytes) = natural_library(&root.0);
    execute(direct);
    let mut header = header_of(&bytes);
    assert!(header
        .files
        .iter()
        .any(|member| member.name == "minstd" && member.source == LOCAL_STEP));
    assert_eq!(header.links.len(), 1);
    assert_eq!(header.links[0].from, "main.wang");
    assert_eq!(header.links[0].package, "minstd");
    assert_ne!(header.links[0].to, "minstd");
    assert!(header
        .files
        .iter()
        .any(|member| member.name == header.links[0].to));
    execute(wanglib::open_bytes(&bytes).unwrap().program);

    // The existing unlinked bare import remains a stock fallback, even if a
    // quoted sibling already loaded a different supplied module with its name.
    let embedded = header.links.pop().unwrap().to;
    header.files.retain(|member| member.name != embedded);
    execute(wanglib::open_bytes(&bytes_of(&header)).unwrap().program);

    fs::write(
        root.0.join("minstd"),
        r#"import minstd as stock;
fn main() -> int { Assert(stock.step(1) == 48271); return 71; }
"#,
    )
    .unwrap();
    let (direct, bytes) = encode(&root.0, "minstd");
    execute(direct);
    let header = header_of(&bytes);
    assert_eq!(header.entry, "minstd");
    assert_ne!(header.links[0].to, header.entry);
    execute(wanglib::open_bytes(&bytes).unwrap().program);
}

fn assert_missing_member(header: &LibHeader, import: &str, target: &str) {
    let failure = wanglib::open_embed_archive_diagnostics(&bytes_of(header), None)
        .err()
        .expect("a missing member must not fall back to an embedded package");
    let EmbedArchiveOpenError::Checked(diagnostics) = failure else {
        panic!("expected checked source diagnostics, got {failure:?}");
    };
    let diagnostic = diagnostics
        .iter()
        .find(|d| d.code.as_deref() == Some("E_ARCHIVE_MISSING_MEMBER"))
        .expect("missing stable located diagnostic");
    let source = diagnostic.file.as_ref().unwrap();
    let span = diagnostic.span.unwrap();
    assert_eq!(source.path, Path::new("main.wang"));
    assert!(source.text[span.start as usize..span.end as usize].contains(import));
    assert!(diagnostic.message.contains(target));
}

#[test]
fn ordinary_abi2_reports_missing_quoted_and_explicit_targets_at_the_import() {
    let root = Scratch::new();
    let (_, bytes) = natural_library(&root.0);
    let mut header = header_of(&bytes);
    header.files.retain(|member| member.name != "minstd");
    assert_missing_member(&header, "\"./minstd\"", "minstd");

    // Isolate the explicit edge with a missing bare builtin target. It
    // may not fall back, even though the same import could without a link.
    let mut header = header_of(&bytes);
    header
        .files
        .iter_mut()
        .find(|member| member.name == "main.wang")
        .unwrap()
        .source = r#"import minstd as stock; fn main() { Assert(stock.step(1) == 48271); }"#.into();
    header.files.retain(|member| member.name != "minstd");
    header.links[0].to = "minstd".into();
    assert_missing_member(&header, "minstd", "minstd");
}

#[test]
fn ordinary_abi2_normalizes_link_owners_without_collapsing_distinct_spellings() {
    let root = Scratch::new();
    let (_, bytes) = natural_library(&root.0);
    let mut header = header_of(&bytes);
    let stock = header.links[0].to.clone();
    header.links[0].from = r".\main.wang".into();
    header
        .files
        .iter_mut()
        .find(|member| member.name == stock)
        .unwrap()
        .source = LOCAL_STEP.into();
    let entry = header
        .files
        .iter_mut()
        .find(|member| member.name == "main.wang")
        .unwrap();
    entry.name = "./main.wang".into();
    entry.source = MAIN.replace("stock.step(1) == 48271", "stock.step(1) == 73");

    // An alternate source spelling retains the explicit package link.
    // Silently replacing it with real embedded fallback would return 48271.
    execute(wanglib::open_bytes(&bytes_of(&header)).unwrap().program);
    let mut absent = header.clone();
    absent.links[0].to = "fs".into();
    assert_missing_member(&absent, "minstd", "fs");

    let mut duplicate = header.links[0].clone();
    duplicate.from = "main.wang".into();
    header.links.push(duplicate);
    let reject = |header: &LibHeader| {
        let err = wanglib::open_bytes(&bytes_of(header)).err().unwrap();
        assert!(err.contains("E_ARCHIVE_DUPLICATE: conflicting source spellings"));
        assert!(err.contains("main.wang") && err.contains("minstd"));
    };
    reject(&header);
    header.links[1].to = "fs".into();
    reject(&header);

    // Two genuine same-source imports under different aliases still produce
    // and reopen the writer's identical links.
    fs::write(
        root.0.join("main.wang"),
        MAIN.replace("fn main()", "import minstd as repeated;\nfn main()")
            .replace(
                "return 71;",
                "Assert(repeated.step(1) == 48271); return 71;",
            ),
    )
    .unwrap();
    let (direct, bytes) = encode(&root.0, "main.wang");
    execute(direct);
    let header = header_of(&bytes);
    assert_eq!(header.links.len(), 2);
    assert_eq!(header.links[0].from, header.links[1].from);
    assert_eq!(header.links[0].package, header.links[1].package);
    assert_eq!(header.links[0].to, header.links[1].to);
    execute(wanglib::open_bytes(&bytes).unwrap().program);
}
