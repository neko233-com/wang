//! One real Win64 typed DLL boundary, without a stock CLI or a spawned app.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use object::{
    read::pe::PeFile64, Architecture, BinaryFormat, LittleEndian, Object, ObjectKind, ObjectSection,
    ObjectSymbol, RelocationTarget, SectionKind,
};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use wang_core::{driver::build_sources, host::BufferHost, interp::Vm, Build};

const TEMPLATE: &str = include_str!("../../../tests/fixtures/win64-mixed-typed-ffi.wang");
const TOKEN: &str = "\"__WANG_TEST_OWNED_FFI_DLL__\"";
const DLL: &str = "wang_w152_mixed_ffi.dll";
const EXPORTS: [&[u8]; 3] = [
    b"wang_ffi_probe_mix",
    b"wang_ffi_probe_return_f32",
    b"wang_ffi_probe_return_i8",
];

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn local_dll_literal(path: &Path) -> &str {
    let path = path.to_str().expect("this fixture uses an ASCII Windows path");
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let raw = path.as_bytes();
    assert!(raw.len() >= 4 && raw.len() < 260 && raw[0].is_ascii_alphabetic()
        && &raw[1..3] == b":\\" && !path[2..].contains(':'));
    assert!(raw.iter().all(|b| b.is_ascii_graphic() || *b == b' '));
    assert!(path.ends_with(&format!("\\{DLL}")));
    path
}

fn checked(path: &Path) -> (String, Build) {
    assert_eq!(TEMPLATE.matches(TOKEN).count(), 1);
    let quoted = serde_json::to_string(local_dll_literal(path)).unwrap();
    let source = TEMPLATE.replacen(TOKEN, &quoted, 1);
    let checked = build_sources(
        "main.wang",
        &[("main.wang".into(), source.clone())],
    ).unwrap();
    let mut imports: Vec<_> = checked.functions.values().filter_map(|f| {
        f.dll.as_deref().map(|dll| {
            assert_eq!(dll, local_dll_literal(path));
            wang_core::ffi::validate_dll_signature(f).unwrap();
            f.name.as_bytes()
        })
    }).collect();
    imports.sort_unstable();
    assert_eq!(imports.as_slice(), &EXPORTS);
    (source, Build::from_checked(checked, PathBuf::new(), "win64_mixed_ffi", "1.0.0"))
}

#[test]
fn checked_vm_refuses_mixed_width_dll_before_binding() {
    let parent = env::temp_dir().join(format!("wang-w152-before-bind-{}", std::process::id()));
    let missing = parent.join(DLL);
    assert!(matches!(fs::symlink_metadata(&parent), Err(error) if error.kind() == io::ErrorKind::NotFound));
    let (_, build) = checked(&missing);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(build.program, false).unwrap();
    let failure = vm.run().unwrap_err();
    assert_eq!(failure.len(), 1, "{failure:?}");
    assert_eq!(failure[0].code.as_deref(), Some("E_FFI_VM_ABI"));
    assert!(failure[0].message.ends_with(
        "VM DLL import wang_ffi_probe_mix: more than two arguments; expected zero or one integer/float/ptr argument and integer/float/ptr/void result, or two int32/uint32/int64/uint64/float32/float64 arguments and a result of those types or void"
    ), "{failure:?}");
    assert!(vm.host().take_out().is_empty());
    assert!(matches!(fs::symlink_metadata(&missing), Err(error) if error.kind() == io::ErrorKind::NotFound));
}

fn plain_dir(path: &Path) {
    for ancestor in path.ancestors() {
        let meta = fs::symlink_metadata(ancestor).unwrap();
        assert!(meta.is_dir() && meta.file_attributes() & 0x400 == 0, "unowned path: {ancestor:?}");
    }
}

fn physical_end(pe: &PeFile64<'_>) -> Option<u64> {
    pe.section_table().iter().filter_map(|section| {
        let size = u64::from(section.size_of_raw_data.get(LittleEndian));
        let start = u64::from(section.pointer_to_raw_data.get(LittleEndian));
        (size != 0).then_some(start + size)
    }).max()
}

fn held_dll(path: &Path, want: &str, expected: &[&[u8]]) -> (File, String) {
    const DLL_CAP: u64 = 2 * 1024 * 1024;
    let metadata = fs::symlink_metadata(path).unwrap();
    assert!(metadata.is_file() && metadata.file_attributes() & 0x400 == 0);
    assert!((512..=DLL_CAP).contains(&metadata.len()));
    // FILE_SHARE_READ alone: no writer or replacement while proving the DLL.
    let file = OpenOptions::new().read(true).share_mode(1).open(path).unwrap();
    let mut bytes = Vec::new();
    (&file).take(DLL_CAP + 1).read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len() as u64, metadata.len());
    let sha = digest(&bytes);
    assert_eq!(sha, want.to_ascii_lowercase());
    let dll = PeFile64::parse(&*bytes).unwrap();
    let flags = dll.nt_headers().file_header.characteristics.get(LittleEndian);
    assert!(flags.contains(object::pe::IMAGE_FILE_DLL));
    assert_eq!(dll.architecture(), Architecture::X86_64);
    assert_eq!(physical_end(&dll), Some(bytes.len() as u64));
    let text = dll.section_by_name(".text").unwrap();
    let mut exports: Vec<_> = dll.exports().unwrap().map(|export| {
        let export = export.unwrap();
        let object::ExportTarget::Address { address } = export.target() else {
            panic!("forwarded export is not this C fixture");
        };
        assert!(address.checked_sub(text.address()).is_some_and(|offset| offset < text.size()));
        export.name().into_name().unwrap().to_vec()
    }).collect();
    exports.sort_unstable();
    assert_eq!(exports.iter().map(Vec::as_slice).collect::<Vec<_>>().as_slice(), expected);
    (file, sha)
}

#[test]
#[ignore = "link-only with an externally owned measured Win64 C fixture DLL; does not execute either PE"]
fn checked_native_mixed_width_dll_links_one_ordinary_win64_image() {
    assert!(env::var_os("WANG_AOT_CC").is_none(), "hosted override is not this fixture");
    let parent = PathBuf::from(env::var_os("WANG_TEST_WIN64_MIXED_FFI_LINK_DIR").unwrap());
    assert!(parent.is_absolute());
    plain_dir(&parent);
    let parent = parent.canonicalize().unwrap();
    let input = parent.join("runtime");
    let dll = input.join(DLL);
    plain_dir(&input);
    assert_eq!(fs::read_dir(&input).unwrap().map(|row| row.unwrap().file_name()).collect::<Vec<_>>(),
        [std::ffi::OsString::from(DLL)]);
    let want = env::var("WANG_TEST_WIN64_MIXED_FFI_DLL_SHA256").unwrap();
    assert!(want.len() == 64 && want.bytes().all(|b| b.is_ascii_hexdigit()));
    let (_held, dll_sha) = held_dll(&dll, &want, &EXPORTS);
    let (source, build) = checked(&dll);

    let linked = parent.join("linked");
    fs::create_dir(&linked).unwrap();
    let product = wang_aot::build_bin_with_plan(&build, Some(&linked), false, None, false).unwrap();
    assert_eq!(product.target, "x86_64-pc-windows-msvc");
    assert!(product.pe_runtime.is_some(), "ordinary in-tree runtime required");
    assert_eq!(product.object.parent(), Some(linked.as_path()));
    assert_eq!(product.executable.parent(), Some(linked.as_path()));

    let object = fs::read(&product.object).unwrap();
    let coff = object::File::parse(&*object).unwrap();
    assert_eq!(coff.format(), BinaryFormat::Coff);
    assert_eq!(coff.kind(), ObjectKind::Relocatable);
    assert_eq!(coff.architecture(), Architecture::X86_64);
    let mut resolves = 0;
    for section in coff.sections().filter(|section| section.kind() == SectionKind::Text) {
        for (_, relocation) in section.relocations() {
            let RelocationTarget::Symbol(id) = relocation.target() else { continue };
            let target = coff.symbol_by_index(id).unwrap();
            if target.name().ok() == Some("wang_ffi_resolve_typed_utf8") {
                assert!(target.is_undefined(), "resolver belongs to the normal runtime");
                resolves += 1;
            }
        }
    }
    assert_eq!(resolves, EXPORTS.len(), "one real resolver edge per typed adapter");

    let binary = fs::read(&product.executable).unwrap();
    let pe = PeFile64::parse(&*binary).unwrap();
    assert_eq!(pe.kind(), ObjectKind::Executable);
    assert_eq!(pe.architecture(), Architecture::X86_64);
    assert_eq!(pe.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI);
    assert_eq!(physical_end(&pe), Some(binary.len() as u64));
    let text = pe.section_by_name(".text").unwrap();
    assert!(pe.entry().checked_sub(text.address()).is_some_and(|offset| offset < text.size()));
    assert!(pe.exports().unwrap().next().is_none());

    let mut seen = [false; 3];
    for import in pe.imports().unwrap() {
        let import = import.unwrap();
        assert!(import.library().eq_ignore_ascii_case(b"kernel32.dll"));
        match import.name().into_name().unwrap() {
            b"LoadLibraryW" => seen[0] = true,
            b"GetProcAddress" => seen[1] = true,
            b"WriteFile" => seen[2] = true,
            _ => (),
        }
    }
    assert_eq!(seen, [true; 3], "real runtime must resolve exports and publish stdout");
    println!("win64-mixed-ffi-link/1 template={} source={} dll={} obj={} pe={} exe={}",
        digest(TEMPLATE.as_bytes()), digest(source.as_bytes()), dll_sha, digest(&object),
        digest(&binary), product.executable.display());
}

const UNICODE_TEMPLATE: &str = include_str!("../../../tests/fixtures/win64-unicode-typed-ffi.wang");
const UNICODE_DLL: &str = "wang_w154_\u{6d4b}\u{1f680}.dll";
const UNICODE_OUTPUT: &str = "win64 typed unicode ffi: ok\n";

fn unicode_case() -> (PathBuf, File, String, String, Build) {
    let parent = PathBuf::from(env::var_os("WANG_TEST_WIN64_UNICODE_FFI_DIR").unwrap());
    assert!(parent.is_absolute());
    plain_dir(&parent);
    let parent = parent.canonicalize().unwrap();
    let input = parent.join("runtime");
    let dll = input.join(UNICODE_DLL);
    plain_dir(&input);
    assert_eq!(fs::read_dir(&input).unwrap().map(|row| row.unwrap().file_name()).collect::<Vec<_>>(),
        [std::ffi::OsString::from(UNICODE_DLL)]);
    let want = env::var("WANG_TEST_WIN64_UNICODE_FFI_DLL_SHA256").unwrap();
    assert!(want.len() == 64 && want.bytes().all(|b| b.is_ascii_hexdigit()));
    let (held, sha) = held_dll(&dll, &want, &[b"wang_ffi_unicode_probe"]);
    let path = dll.to_str().unwrap();
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let bytes = path.as_bytes();
    assert!(bytes.len() > UNICODE_DLL.len() && bytes[0].is_ascii_alphabetic()
        && &bytes[1..3] == b":\\" && path.encode_utf16().count() < 260);
    assert!(path[2..].chars().all(|c| !c.is_control() && !matches!(c, ':' | '{' | '}' | '"')));
    assert!(path.ends_with(UNICODE_DLL));
    assert_eq!(UNICODE_TEMPLATE.matches(TOKEN).count(), 1);
    let source = UNICODE_TEMPLATE.replacen(TOKEN, &serde_json::to_string(path).unwrap(), 1);
    let project = build_sources("main.wang", &[("main.wang".into(), source.clone())]).unwrap();
    let mut imports = project.functions.values().filter(|f| f.dll.is_some());
    let import = imports.next().unwrap();
    assert!(imports.next().is_none());
    assert_eq!(import.name, "wang_ffi_unicode_probe");
    assert_eq!(import.dll.as_deref(), Some(path));
    let build = Build::from_checked(project, PathBuf::new(), "win64_unicode_ffi", "1.0.0");
    (parent, held, sha, source, build)
}

#[test]
#[ignore = "requires the exact owned W154 Win64 DLL with the literal non-ASCII filename"]
fn checked_vm_calls_the_exact_wide_named_scalar_dll() {
    let (_, _held, _, _, build) = unicode_case();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(build.program, false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), UNICODE_OUTPUT);
    assert!(vm.host().take_err().is_empty());
}

#[test]
#[ignore = "links a distinct ordinary Win64 PE; a separate bounded runner executes it"]
fn checked_native_links_the_exact_wide_loader_for_the_scalar_dll() {
    assert!(env::var_os("WANG_AOT_CC").is_none(), "hosted override is not this fixture");
    let (parent, _held, dll_sha, source, build) = unicode_case();
    let linked = parent.join("linked-wide");
    fs::create_dir(&linked).unwrap();
    let product = wang_aot::build_bin_with_plan(&build, Some(&linked), false, None, false).unwrap();
    assert_eq!(product.target, "x86_64-pc-windows-msvc");
    assert!(product.pe_runtime.is_some(), "ordinary in-tree runtime required");
    assert_eq!(product.object.parent(), Some(linked.as_path()));
    assert_eq!(product.executable.parent(), Some(linked.as_path()));

    let object_bytes = fs::read(&product.object).unwrap();
    let object = object::File::parse(&*object_bytes).unwrap();
    assert_eq!(object.format(), BinaryFormat::Coff);
    assert_eq!(object.architecture(), Architecture::X86_64);
    let mut typed = 0;
    for section in object.sections().filter(|section| section.kind() == SectionKind::Text) {
        for (_, relocation) in section.relocations() {
            let RelocationTarget::Symbol(id) = relocation.target() else { continue };
            let symbol = object.symbol_by_index(id).unwrap();
            match symbol.name().ok() {
                Some("wang_ffi_resolve_typed_utf8") => {
                    assert!(symbol.is_undefined());
                    typed += 1;
                }
                Some("wang_ffi_resolve" | "wang_ptr_resolve") => panic!("non-typed resolver"),
                _ => {}
            }
        }
    }
    assert_eq!(typed, 1);

    let bytes = fs::read(&product.executable).unwrap();
    let pe = PeFile64::parse(&*bytes).unwrap();
    assert_eq!(pe.kind(), ObjectKind::Executable);
    assert_eq!(pe.architecture(), Architecture::X86_64);
    assert_eq!(pe.nt_headers().optional_header.subsystem.get(LittleEndian),
        object::pe::IMAGE_SUBSYSTEM_WINDOWS_CUI);
    assert_eq!(physical_end(&pe), Some(bytes.len() as u64));
    let text = pe.section_by_name(".text").unwrap();
    assert!(pe.entry().checked_sub(text.address()).is_some_and(|offset| offset < text.size()));
    let mut seen = [false; 3];
    for import in pe.imports().unwrap() {
        let import = import.unwrap();
        assert!(import.library().eq_ignore_ascii_case(b"kernel32.dll"));
        match import.name().into_name().unwrap() {
            b"LoadLibraryW" => seen[0] = true,
            b"MultiByteToWideChar" => seen[1] = true,
            b"GetProcAddress" => seen[2] = true,
            b"LoadLibraryA" => panic!("typed Win64 native DLL call has an ANSI import"),
            _ => (),
        }
    }
    assert_eq!(seen, [true; 3]);
    println!("win64-unicode-ffi-link/1 source={} dll={} obj={} pe={} exe={}",
        digest(source.as_bytes()), dll_sha, digest(&object_bytes), digest(&bytes),
        product.executable.display());
}
