//! Real same-profile GUI inputs and a checked native-only trim refusal.
#![cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use object::{read::pe::PeFile64, Architecture, BinaryFormat, LittleEndian, NameOrOrdinal,
    Object, ObjectSection, ObjectSymbol, RelocationTarget};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::windows::{ffi::OsStrExt, fs::MetadataExt, io::AsRawHandle};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    FILE_ATTRIBUTE_REPARSE_POINT};

const MANIFEST: &str = include_str!("../../../tests/fixtures/d06-native-trim/wang.toml");
const EMPTY: &str = include_str!("../../../tests/fixtures/d06-native-trim/empty.wang");
const TERRAIN: &str = include_str!("../../../tests/fixtures/d06-native-trim/terrain.wang");
const OPTIONAL: &str = include_str!("../../../tests/fixtures/d06-native-trim/optional.wang");
const REQUIRED_JSON: &str = include_str!("../../../tests/fixtures/d06-native-trim/required-json.wang");
const OPTIONAL_IMPORT: &str = "import \"optional.wang\" as optional;\n";
const MARKER: &[u8] = b"d06: optional clock initialized 7aa2";
const PRODUCT: [&str; 3] = ["trim-terrain.obj", "trim-terrain.exe", "wang.pack.json"];
const OUT: [&str; 4] = ["empty", "single", "full", "trimmed"];
const LIMIT: u64 = 2 * 1024 * 1024;

struct Fixture(PathBuf);

impl Fixture {
    fn output(&self, leaf: &str) -> PathBuf { self.0.join(leaf) }

    fn run(&self, exe: &Path, cwd: &Path, tail: &str, exit: i32) -> windows_job::Capture {
        let home = self.0.join("home");
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let mut vars = BTreeMap::<&str, OsString>::new();
        for key in ["HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP", "WANG_HOME"] {
            vars.insert(key, home.clone().into());
        }
        vars.insert("PATH", system.join("System32").into());
        vars.insert("SYSTEMROOT", system.clone().into());
        vars.insert("WINDIR", system.into());
        vars.insert("GIT_ALLOW_PROTOCOL", "none".into());
        let mut block = Vec::new();
        for (key, value) in vars {
            block.extend(key.encode_utf16());
            block.push('=' as u16);
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);
        let mut image = windows_job::Image::new(exe);
        image.cwd = Some(cwd);
        image.tail = tail;
        image.environment = Some(&block);
        let seen = image.capture(Some(Duration::from_secs(20))).unwrap();
        assert!(seen.issues.is_empty(), "{tail}: {:?}", seen.issues);
        assert_eq!(seen.status.as_ref().and_then(|status| status.code()), Some(exit), "{tail}: {:?}", seen.stderr);
        seen
    }

    fn build(&self, leaf: &str, selectors: &str, exit: i32) -> windows_job::Capture {
        let args = format!("build-bin . --backend native --mode app --no-plugins --profile tiny -o {leaf}{selectors}");
        self.run(Path::new(env!("CARGO_BIN_EXE_wang")), &self.0, &args, exit)
    }

    fn cleanup(&self) -> io::Result<()> {
        let root = &self.0;
        if root.canonicalize()? != *root || root.parent() != Some(std::env::temp_dir().canonicalize()?.as_path()) {
            return Err(io::Error::other("lost trim fixture root"));
        }
        let plain = |path: &Path, is_dir| -> io::Result<bool> {
            match fs::symlink_metadata(path) {
                Ok(meta) => {
                    let right_type = if is_dir { meta.is_dir() } else { meta.is_file() };
                    if right_type && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
                        && path.canonicalize()? == path
                    { Ok(true) } else { Err(io::Error::other("unexpected trim fixture path type")) }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(e) => Err(e),
            }
        };
        for leaf in OUT {
            let dir = self.output(leaf);
            if !plain(&dir, true)? { continue; }
            for name in PRODUCT {
                let path = dir.join(name);
                if plain(&path, false)? { fs::remove_file(path)?; }
            }
            fs::remove_dir(dir)?;
        }
        for leaf in ["main.wang", "optional.wang", "wang.toml"] {
            let path = root.join(leaf);
            if plain(&path, false)? { fs::remove_file(path)?; }
        }
        let home = root.join("home");
        if plain(&home, true)? { fs::remove_dir(home)?; }
        fs::remove_dir(root)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if self.0.exists() {
            if let Err(error) = self.cleanup() { eprintln!("owned trim fixture cleanup refused: {error}"); }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Pin {
    id: (u32, u32, u32),
    len: u64,
    sha256: [u8; 32],
}

fn read(path: &Path) -> (Pin, Vec<u8>) {
    let file = File::open(path).unwrap();
    let len = file.metadata().unwrap().len();
    assert!((1..=LIMIT).contains(&len));
    // SAFETY: fixed Win32 POD and a live borrowed File handle.
    let mut id: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    assert_ne!(unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut id) }, 0);
    assert_ne!((id.nFileIndexHigh, id.nFileIndexLow), (0, 0));
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(LIMIT + 1).read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len() as u64, len);
    (Pin { id: (id.dwVolumeSerialNumber, id.nFileIndexHigh, id.nFileIndexLow),
        len, sha256: Sha256::digest(&bytes).into() }, bytes)
}

fn contains(bytes: &[u8], marker: &[u8]) -> bool {
    bytes.windows(marker.len()).any(|window| window == marker)
}

fn inspect(dir: &Path, included: Option<bool>) -> [Pin; 3] {
    let observed: BTreeSet<_> = fs::read_dir(dir).unwrap()
        .map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(observed, BTreeSet::from(PRODUCT.map(OsString::from)));
    let [(obj, obj_bytes), (exe, exe_bytes), (pack, pack_bytes)] = PRODUCT.map(|name| read(&dir.join(name)));
    let coff = object::File::parse(obj_bytes.as_slice()).unwrap();
    let pe = PeFile64::parse(exe_bytes.as_slice()).unwrap();
    assert_eq!(coff.format(), BinaryFormat::Coff);
    assert_eq!(coff.architecture(), Architecture::X86_64);
    assert_eq!(pe.architecture(), Architecture::X86_64);
    assert_eq!(pe.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_GUI);
    assert_ne!(pe.entry(), 0);

    let full = included == Some(true);
    assert_eq!(contains(&obj_bytes, MARKER), full);
    assert_eq!(contains(&exe_bytes, MARKER), full);
    // Actual ordinary code references, not declarations or missing debug names.
    let clock_edge = coff.sections().flat_map(|section| section.relocations()).any(|(_, reloc)| {
        let RelocationTarget::Symbol(index) = reloc.target() else { return false };
        let symbol = coff.symbol_by_index(index).unwrap();
        symbol.is_undefined() && symbol.name().ok() == Some("wang_win_os")
    });
    assert_eq!(clock_edge, full);
    let coff_text = coff.sections().filter(|s| s.name().is_ok_and(|n| n.starts_with(".text")))
        .map(|s| s.size()).sum::<u64>();
    let pe_text = pe.section_by_name(".text").unwrap().size();
    assert!(coff_text > 0 && pe_text > 0);

    let imports: Vec<_> = pe.imports().unwrap().collect::<object::Result<_>>().unwrap();
    let libraries: BTreeSet<_> = imports.iter().map(|item| {
        std::str::from_utf8(item.library()).unwrap().to_ascii_lowercase()
    }).collect();
    assert!(libraries.contains("kernel32.dll"));
    assert!(!libraries.contains("ws2_32.dll"));
    if full {
        assert!(imports.iter().any(|item| matches!(item.name(),
            NameOrOrdinal::Name(symbol) if symbol == b"GetSystemTimeAsFileTime")));
    }
    let doc: Value = serde_json::from_slice(&pack_bytes).unwrap();
    assert_eq!(doc["format"], "wang-pack/1");
    assert_eq!(doc["mode"], "app");
    assert_eq!(doc["target"], "bin-aot");
    assert!(!contains(&pack_bytes, MARKER));
    let info = &doc["retention"];
    assert_eq!(info["granularity"], "module");
    assert_eq!(info["triple"], "x86_64-pc-windows-msvc");
    assert_eq!(info["plugins"], false);
    assert_eq!(info["object"]["bytes"], obj.len);
    assert_eq!(info["image"]["bytes"], exe.len);
    assert_eq!(info["image"]["linked_bytes"], exe.len);
    assert_eq!(info["image"]["appended_bytes"], 0);
    assert!(info.get("functions").is_none());
    let stated: BTreeSet<_> = info["image"]["imports"]["libraries"].as_array().unwrap()
        .iter().map(|s| s.as_str().unwrap().to_ascii_lowercase()).collect();
    assert_eq!(stated, libraries);
    let stats = &info["pe_runtime"];
    let domains: BTreeSet<_> = stats["domains"].as_array().unwrap()
        .iter().map(|s| s.as_str().unwrap()).collect();
    assert_eq!(domains, if full { BTreeSet::from(["os"]) } else { BTreeSet::new() });
    let kept = stats["kept_raw_bytes"].as_u64().unwrap();
    let omitted = stats["omitted_raw_bytes"].as_u64().unwrap();
    assert!(kept > 0 && omitted > 0);

    let rows = info["modules"].as_array().unwrap();
    let main = rows.iter().find(|row| row["file"] == "main.wang").unwrap();
    assert_eq!(main["state"], "included");
    assert_eq!(main["id"], doc["entry_module"]);
    if let Some(included) = included {
        assert_eq!(rows.len(), 2);
        let extra = rows.iter().find(|row| row["file"] == "optional.wang").unwrap();
        assert_eq!(main["imports"], serde_json::json!([extra["id"].as_u64().unwrap()]));
        assert_eq!(extra["state"], if included { "included" } else { "excluded" });
        assert_eq!(info["requested_pruning"], if included { serde_json::json!([]) }
            else { serde_json::json!(["optional"]) });
    } else {
        assert_eq!(rows.len(), 1);
        assert_eq!(main["imports"], serde_json::json!([]));
        assert_eq!(info["requested_pruning"], serde_json::json!([]));
    }
    eprintln!("{}: coff={} text={} pe={} text={} runtime-kept={} runtime-omitted={} domains={domains:?} imports={libraries:?}",
        dir.file_name().unwrap().to_string_lossy(), obj.len, coff_text, exe.len, pe_text, kept, omitted);
    [obj, exe, pack]
}

#[test]
fn native_gui_d06_empty_single_full_and_trimmed_share_exact_profile() {
    let fixture = Fixture(support::exclusive_temp_dir("d06-trim").canonicalize().unwrap());
    fs::create_dir(fixture.0.join("home")).unwrap();
    fs::write(fixture.0.join("wang.toml"), MANIFEST).unwrap();
    fs::write(fixture.0.join("optional.wang"), OPTIONAL).unwrap();
    let main = fixture.0.join("main.wang");
    let app = format!("{OPTIONAL_IMPORT}{TERRAIN}");
    let mut trimmed = None;
    for (leaf, src, selectors, included, expected) in [
        ("empty", EMPTY, "", None, &b""[..]),
        ("single", TERRAIN, "", None, &b"27\n"[..]),
        ("full", app.as_str(), "", Some(true), &b"d06: optional clock initialized 7aa2\n27\n"[..]),
        ("trimmed", app.as_str(), " --prune=optional", Some(false), &b"27\n"[..]),
    ] {
        fs::write(&main, src).unwrap();
        let out = fixture.output(leaf);
        assert!(!out.exists(), "expected an independent build destination");
        let build = fixture.build(leaf, selectors, 0);
        assert!(build.stderr.is_empty(), "{leaf}: {:?}", build.stderr);
        let observed = inspect(&out, included);
        let app = fixture.run(&out.join(PRODUCT[1]), &out, "", 0);
        assert_eq!(app.stdout, expected, "{leaf}");
        assert!(app.stderr.is_empty(), "{leaf}");
        if leaf == "trimmed" { trimmed = Some(observed); }
    }

    fs::write(&main, REQUIRED_JSON).unwrap();
    let refused = fixture.build("trimmed", " --prune=JsOn", 1);
    assert!(refused.stdout.is_empty());
    let why = String::from_utf8(refused.stderr).unwrap();
    assert!(why.contains("builtin module `json` is pruned") && why.contains("JSON global default initialization"), "{why}");
    // Reopen the exact earlier independently-held files after failing on the
    // new input. A fallback bundle, truncation, or replacement all fail here.
    let before = trimmed.unwrap();
    let out = fixture.output("trimmed");
    assert_eq!(before, PRODUCT.map(|name| read(&out.join(name)).0));
    assert_eq!(fs::read_dir(&out).unwrap().count(), PRODUCT.len());
    assert!(fs::read_dir(fixture.0.join("home")).unwrap().next().is_none());
    fixture.cleanup().unwrap();
}
