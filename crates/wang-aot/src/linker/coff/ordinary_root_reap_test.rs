//! One private C-host link proof. No generated object, stock FS object, or
//! default dispatch. The measured C and stack inputs are never rebuilt here.

use super::{builtin_stub, external_dll, link_pe32plus, map_section, parse_coff, reach, ObjIn, SymIn};
use crate::linker::{embedded_asset, RUNTIME_LOG_PREFIX, RUNTIME_SYNC_PREFIX, RUNTIME_TYPES_PREFIX};
use crate::WindowsSubsystem;
use object::{Architecture, BinaryFormat, NameOrOrdinal, Object, ObjectKind, ObjectSection};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io::Read, os::windows::fs::OpenOptionsExt, path::PathBuf};

const HOST: &str = "8BDA9AB22DB4A684F11873E4230C835508C3C2B2996081C2B9F489808A3A3F3C";
const STACK: &str = "DBE5847427F8B1BA28461351A55D754D7373E2A49E3667FC35D42479E40B7E18";
const TYPES: &str = "BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E";
const SYNC: &str = "EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942";
const LOG: &str = "E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572";

const EXTERNALS: [&str; 22] = [
    "CloseHandle", "CreateEventA", "CreateThread", "EnterCriticalSection", "ExitProcess",
    "GetCurrentProcessId", "GetCurrentThreadId", "GetEnvironmentVariableA", "GetLastError",
    "GetProcessIdOfThread", "GetStdHandle", "GetThreadId", "GetTickCount64",
    "InitializeCriticalSection", "LeaveCriticalSection", "SetEvent", "TlsAlloc",
    "TlsGetValue", "TlsSetValue", "VirtualAlloc", "WaitForSingleObject",
    "WriteFile",
];

fn hash(raw: &[u8]) -> String {
    format!("{:x}", Sha256::digest(raw)).to_ascii_uppercase()
}

fn fixed_file(env: &str, leaf: &str, length: usize, pin: &str) -> Vec<u8> {
    let path = PathBuf::from(std::env::var_os(env).expect("fixed external input unset"));
    assert!(path.is_absolute());
    assert_eq!(path.file_name().and_then(|x| x.to_str()), Some(leaf));
    assert!(fs::symlink_metadata(&path).unwrap().file_type().is_file());
    // FILE_SHARE_READ only, while the separately reviewed runner holds and
    // checks canonical identities through the complete attempt.
    let file = fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap();
    assert_eq!(file.metadata().unwrap().len(), length as u64);
    let mut bytes = Vec::with_capacity(length);
    file.take(length as u64 + 1).read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len(), length);
    assert_eq!(hash(&bytes), pin);
    bytes
}

fn strong_text<'a>(images: &'a [ObjIn], owner: usize, name: &str) -> &'a SymIn {
    let mut symbols = images.iter().enumerate().flat_map(|(index, input)| {
        input.symbols.iter().flatten().map(move |sym| (index, sym))
    }).filter(|(_, sym)| sym.class == 2 && sym.section > 0 && sym.name == name);
    let (index, sym) = symbols.next().expect("strong input definition missing");
    assert_eq!(index, owner);
    assert!(symbols.next().is_none(), "ambiguous input definition");
    let part = &images[owner].sections[sym.section as usize - 1];
    assert_eq!(map_section(&part.name), Some(".text"));
    assert!((sym.value as usize) < part.data.len());
    sym
}

#[test]
#[ignore = "private C-host-only link, requires exactly the held measured COFF and stack inputs"]
fn self_link_private_ordinary_root_reaper() {
    let host = fixed_file("WANG_TEST_ROOT_REAP_OBJECT", "rd-worker-reap.obj", 179_578, HOST);
    let stack = fixed_file("WANG_TEST_ROOT_REAP_STACK", "chkstk.obj", 536, STACK);
    let types = embedded_asset(RUNTIME_TYPES_PREFIX).expect("exact Types asset required");
    let sync = embedded_asset(RUNTIME_SYNC_PREFIX).expect("exact Sync asset required");
    let log = embedded_asset(RUNTIME_LOG_PREFIX).expect("exact Log asset required");
    assert_eq!(hash(types), TYPES);
    assert_eq!(hash(sync), SYNC);
    assert_eq!(hash(log), LOG);
    // Object zero has every mapped contribution rooted by existing reachability.
    // The genuine leaf stack object has just two such contributions. Never put
    // the wide C runtime in that role. Its actual CRT remains the chosen root.
    let inputs = [&stack[..], &host[..], types, sync, log];
    let mut parsed: Vec<_> = inputs.iter().enumerate().map(|(i, bytes)| {
        parse_coff(bytes, &format!("private-reap-{i}")).unwrap()
    }).collect();
    let probe = strong_text(&parsed, 0, "__chkstk");
    let alias = strong_text(&parsed, 0, "_chkstk");
    assert_eq!(probe.section, alias.section);
    assert_eq!(probe.value, 0);
    assert!(alias.value > probe.value);
    let start = strong_text(&parsed, 1, "mainCRTStartup");
    let main = strong_text(&parsed, 1, "main");
    assert_eq!((start.section, main.section), (108, 107));
    assert_eq!((start.value, main.value), (0, 0));
    let start_id = start.section as usize - 1;
    let main_id = main.section as usize - 1;
    let code = &parsed[1].sections[start_id];
    let transfers: Vec<_> = code.relocs.iter().filter(|rel| {
        parsed[1].symbols[rel.sym as usize].as_ref().is_some_and(|sym| sym.name == "main")
    }).map(|rel| (rel.offset, rel.typ)).collect();
    assert_eq!(transfers, vec![(11, 4)]); // AMD64 REL32 immediate of this actual CALL
    assert_eq!(code.data[10], 0xe8);
    assert_eq!(&code.data[11..15], &[0; 4]);
    assert!(code.relocs.iter().all(|rel| rel.offset >= 11));
    let start_prefix = code.data[..11].to_vec();
    let main_sec = &parsed[1].sections[main_id];
    assert!(main_sec.relocs.iter().all(|rel| rel.offset >= 12));
    let main_prefix = main_sec.data[..12].to_vec();

    let live = reach::plan(&mut parsed).unwrap();
    let counts: Vec<_> = (0..5).map(|i| live.live.iter().filter(|&&(obj, _)| obj == i).count()).collect();
    assert_eq!(counts, vec![2, 147, 0, 0, 0]);
    assert!(live.live.contains(&(1, start_id)) && live.live.contains(&(1, main_id)));
    for name in ["wang_task_spawn", "wang_task_spawn_scoped", "wang_task_spawn_fallible"] {
        let old = strong_text(&parsed, 1, name);
        assert!(!live.live.contains(&(1, old.section as usize - 1)), "unrelated spawn made live");
    }
    let expected = BTreeSet::from(EXTERNALS);
    assert_eq!(live.externals.iter().map(String::as_str).collect::<BTreeSet<_>>(), expected);
    for name in &live.externals {
        assert!(builtin_stub(name).is_none());
        assert_eq!(external_dll(name).unwrap(), "kernel32.dll");
    }

    let base = PathBuf::from(std::env::var_os("WANG_TEST_ROOT_REAP_OUTPUT").expect("held output parent unset"));
    assert!(base.is_absolute() && fs::symlink_metadata(&base).unwrap().file_type().is_dir());
    assert_eq!(base.file_name().and_then(|x| x.to_str()), Some("private-root-reap-link"));
    assert!(fs::read_dir(&base).unwrap().next().is_none());
    let product = base.join("products");
    fs::create_dir(&product).unwrap(); // refuse preexisting or substituted output
    let image_path = product.join("rd-worker-reap.exe");
    link_pe32plus(&inputs, &image_path, WindowsSubsystem::Console).unwrap();

    let bytes = fs::read(image_path).unwrap();
    let pe = object::File::parse(&*bytes).unwrap();
    assert_eq!((pe.format(), pe.architecture(), pe.kind()), (BinaryFormat::Pe, Architecture::X86_64, ObjectKind::Executable));
    assert!(pe.is_64());
    let mut imports = BTreeSet::new();
    for entry in pe.imports().unwrap() {
        let entry = entry.unwrap();
        assert!(entry.library().eq_ignore_ascii_case(b"kernel32.dll"));
        let NameOrOrdinal::Name(name) = entry.name() else { panic!("ordinal import"); };
        assert!(imports.insert(std::str::from_utf8(name).unwrap()));
    }
    assert_eq!(imports, expected);
    let text = pe.section_by_name(".text").unwrap();
    let raw = text.data().unwrap();
    let entry = usize::try_from(pe.entry().checked_sub(text.address()).unwrap()).unwrap();
    assert_eq!(&raw[entry..entry + 11], start_prefix.as_slice());
    let rel = i32::from_le_bytes(raw[entry + 11..entry + 15].try_into().unwrap());
    let target = usize::try_from((entry as i64 + 15).checked_add(i64::from(rel)).unwrap()).unwrap();
    assert_eq!(&raw[target..target + 12], main_prefix.as_slice()); // actual relocated CRT CALL
    println!("ordinary-root-reap-link/1 host={HOST} stack={STACK} live=149 kernel32=22 pe={}", hash(&bytes));
}
