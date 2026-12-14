use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use wang_core::driver::build;
use wang_core::wanglib::{encode_for, open_bytes, LibHeader};

const MAGIC: &[u8] = b"WANGLIB\x01";

// Real path packages exercise canonicalization and the checked import order.
// Remove all sources before returning the image to the cold reader.
fn archive(main: &str, local_files: &[&str]) -> (Vec<u8>, LibHeader) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "wang-archive-paths-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let write = |name: &str, text: &str| {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "app/wang.toml",
        r#"[package]
name = "local-app"
entry = "main.wang"
[dependencies]
local_alias = { path = "../library" }
other = { path = "../other" }
"#,
    );
    write("app/main.wang", main);
    for name in local_files {
        write(
            &format!("app/{name}"),
            "pub fn answer() -> int { return 1; }",
        );
    }
    for package in ["library", "other"] {
        write(
            &format!("{package}/wang.toml"),
            &format!("[package]\nname = \"{package}\"\nentry = \"main.wang\"\n"),
        );
    }
    write(
        "library/main.wang",
        r#"import "helper.wang" as h;
pub fn answer() -> int { return h.value(); }"#,
    );
    write(
        "library/helper.wang",
        "pub fn value() -> int { return 41; }",
    );
    write("other/main.wang", "pub fn answer() -> int { return 2; }");

    let project = build(&dir.join("app")).unwrap();
    let bytes = encode_for(&project, "server").unwrap();
    assert_eq!(bytes, encode_for(&project, "server").unwrap());
    let header = serde_json::from_slice(bytes.strip_prefix(MAGIC).unwrap()).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    (bytes, header)
}

fn names(header: &LibHeader) -> Vec<&str> {
    header.files.iter().map(|file| file.name.as_str()).collect()
}

#[test]
fn local_paths_win_in_either_import_order_and_cold_links_keep_relative_imports() {
    let own = r#"import "deps/pkg0/main.wang" as own;"#;
    let dep = "import local_alias as shared;";
    for (first, second) in [(dep, own), (own, dep)] {
        let main = format!(
            "{first}\n{second}\nfn main() {{ Io.Println(shared.answer() + own.answer()); }}"
        );
        let (bytes, header) = archive(&main, &["deps/pkg0/main.wang"]);
        assert_eq!(header.entry, "main.wang");
        assert_eq!(header.links.len(), 1);
        let link = &header.links[0];
        assert_eq!(link.from, "main.wang");
        assert_eq!(link.package, "local_alias");
        assert_eq!(link.to, "deps/pkg1/main.wang");
        let cold = open_bytes(&bytes).unwrap();
        let modules = &cold.program.modules;
        let entry = &modules[cold.program.entry];
        let shared = &modules[entry.aliases["shared"]];
        assert_eq!(shared.path, "deps/pkg1/main.wang");
        assert_eq!(modules[shared.aliases["h"]].path, "deps/pkg1/helper.wang");
        assert_eq!(modules[entry.aliases["own"]].path, "deps/pkg0/main.wang");
    }
}

#[test]
fn two_packages_take_free_slots_in_order_and_skip_whole_local_folders() {
    let (bytes, header) = archive(
        r#"import local_alias as shared;
import other as extra;
import "deps/pkg0/main.wang" as own;
import "deps/pkg2/util.wang" as util;
fn main() { Io.Println(shared.answer() + extra.answer() + own.answer() + util.answer()); }"#,
        &["deps/pkg0/main.wang", "deps/pkg2/util.wang"],
    );
    assert_eq!(
        names(&header),
        [
            "main.wang",
            "deps/pkg1/main.wang",
            "deps/pkg1/helper.wang",
            "deps/pkg3/main.wang",
            "deps/pkg0/main.wang",
            "deps/pkg2/util.wang"
        ]
    );
    assert_eq!(header.links.len(), 2);
    assert_eq!(header.links[0].to, "deps/pkg1/main.wang");
    assert_eq!(header.links[1].to, "deps/pkg3/main.wang");
    open_bytes(&bytes).unwrap();
}

#[test]
fn similar_local_names_do_not_occupy_pkg0_and_duplicate_input_still_fails() {
    let (bytes, mut header) = archive(
        r#"import "deps/pkg00/main.wang" as own;
import "deps/Pkg0/main.wang" as upper;
import local_alias as shared;
fn main() { Io.Println(shared.answer() + own.answer() + upper.answer()); }"#,
        &["deps/pkg00/main.wang", "deps/Pkg0/main.wang"],
    );
    assert_eq!(header.links[0].to, "deps/pkg0/main.wang");
    open_bytes(&bytes).unwrap();

    let mut duplicate = header.files[0].clone();
    duplicate.name = r".\deps\pkg0\main.wang".into();
    header.files.push(duplicate);
    let mut corrupted = MAGIC.to_vec();
    serde_json::to_writer(&mut corrupted, &header).unwrap();
    let error = open_bytes(&corrupted)
        .err()
        .expect("must refuse duplicate keys");
    assert!(error.contains("E_ARCHIVE_DUPLICATE"), "{error}");
}
