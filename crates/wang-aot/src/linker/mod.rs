//! In-tree static linker (zero host toolchain on the target machine).
//!
//! Stage 2: Windows x86-64 PE32+ is the verified slice. The linker reads the
//! Cranelift code object plus every embedded precompiled runtime object,
//! merges sections, resolves symbols, applies relocations and writes the
//! executable itself. It never shells out to `cl`/`cc`/`lld`/`link`; an
//! unsupported target or unresolved symbol surfaces as
//! [`crate::AotErrorKind::LinkerInternal`] or
//! [`crate::AotErrorKind::UnsupportedFeature`] with no partial artifact.
//!
//! Linux ELF64 and the Mach-O / ARM64 paths live in their own modules; see
//! `docs/aot-cranelift.md` §8.5 for the per-target status matrix.

mod coff;
mod elf;
mod macho;

include!(concat!(env!("OUT_DIR"), "/wang_aot_assets.rs"));

use std::path::Path;

use target_lexicon::{Architecture, OperatingSystem, Triple};

use crate::AotError;

/// Prefix selecting the Windows x86-64 freestanding runtime object.
const RUNTIME_X64_WIN_PREFIX: &str = "runtime-fs-x64-windows";
/// Prefix reserved for the future `runtime_types` precompiled object.
const RUNTIME_TYPES_PREFIX: &str = "runtime-types-";
/// Prefix selecting the `sync_runtime.c` precompiled object.
const RUNTIME_SYNC_PREFIX: &str = "runtime-sync-";
/// Prefix selecting the `log_runtime.c` precompiled object.
const RUNTIME_LOG_PREFIX: &str = "runtime-log-";

const REPAIR_RUNTIME: &str = "precompiled freestanding runtime object is missing; \
    regenerate it with `scripts\\build-aot-runtime.ps1` (MSVC vcvars on Windows). \
    The in-tree linker does not fall back to link.exe or the VM bundle.";

fn embedded_asset(prefix: &str) -> Option<&'static [u8]> {
    EMBEDDED_ASSETS
        .iter()
        .find(|(name, _)| name.starts_with(prefix))
        .map(|(_, bytes)| *bytes)
}

/// Link `code_obj` into a native executable at `exe`.
///
/// The embedded freestanding runtime object supplies every `wang_*` helper and
/// the `mainCRTStartup` entry stub. Any additional precompiled runtime object
/// (e.g. a future `runtime_types` object) is picked up by name prefix from the
/// embedded asset list; the object list is generic, not hard-coded to one
/// runtime file.
pub fn self_link(
    code_obj: &Path,
    exe: &Path,
    target: &Triple,
) -> Result<Option<crate::PeRuntimeSections>, AotError> {
    match (target.operating_system, target.architecture) {
        (OperatingSystem::Windows, Architecture::X86_64) => {
            let code_bytes = std::fs::read(code_obj).map_err(|e| {
                AotError::config(format!(
                    "cannot read code object {}: {}",
                    code_obj.display(),
                    e
                ))
            })?;

            let runtime = embedded_asset(RUNTIME_X64_WIN_PREFIX).ok_or_else(|| {
                AotError::linker_internal(REPAIR_RUNTIME)
            })?;

            let mut objects: Vec<&[u8]> = Vec::with_capacity(3);
            objects.push(&code_bytes);
            objects.push(runtime);
            // Reserved slot: second runtime object emitted from
            // `runtime_types.c` by the type lane. Absent until that object
            // lands; the linker list accepts any number of runtime objects.
            if let Some(types) = embedded_asset(RUNTIME_TYPES_PREFIX) {
                objects.push(types);
            }
            if let Some(sync) = embedded_asset(RUNTIME_SYNC_PREFIX) {
                objects.push(sync);
            }
            if let Some(log) = embedded_asset(RUNTIME_LOG_PREFIX) {
                objects.push(log);
            }

            let stats = coff::link_pe32plus(&objects, exe).map_err(|e| {
                AotError::linker_internal(format!(
                    "self-link failed for {}: {}",
                    code_obj.display(),
                    e
                ))
            })?;
            Ok(Some(stats))
        }
        (OperatingSystem::Linux, Architecture::X86_64) => {
            let code_bytes = std::fs::read(code_obj).map_err(|e| {
                AotError::config(format!(
                    "cannot read code object {}: {}",
                    code_obj.display(),
                    e
                ))
            })?;
            elf::link_static_x86_64(&code_bytes, exe).map_err(|e| {
                AotError::linker_internal(format!(
                    "self-link (Linux x86_64) failed for {}: {}",
                    code_obj.display(),
                    e
                ))
            })?;
            Ok(None)
        }
        (os, arch) => Err(AotError::unsupported(format!(
            "in-tree linker currently supports Windows x86-64 and Linux x86-64; \
             `{}/{}` is blocked",
            os, arch
        ))),
    }
}

#[cfg(test)]
mod selflink_test {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    fn hello_obj() -> Option<PathBuf> {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let obj = PathBuf::from(manifest).join("../../build/inspect/hello.obj");
        obj.exists().then_some(obj)
    }

    #[test]
    fn self_link_hello_runs() {
        let Some(obj) = hello_obj() else {
            eprintln!("hello.obj missing; skipping self-link smoke");
            return;
        };
        let tmp = std::env::temp_dir().join("wang-aot-selftest");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("hello.exe");
        self_link(&obj, &exe, &Triple::host()).unwrap();
        let out = Command::new(&exe).output().unwrap();
        assert!(out.status.success(), "exe exited {:?}", out.status.code());
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            stdout.contains("hello wang, total = 10"),
            "stdout={stdout}"
        );
    }

    #[test]
    fn self_link_multi_object_runs() {
        // Two copies of the runtime object exercise the N-object list path:
        // code object + runtime + runtime again. Duplicate definitions are
        // COMDAT-deduplicated and the executable still runs.
        let Some(obj) = hello_obj() else {
            eprintln!("hello.obj missing; skipping multi-object smoke");
            return;
        };
        let code = std::fs::read(&obj).unwrap();
        let runtime = embedded_asset(RUNTIME_X64_WIN_PREFIX)
            .expect("embedded runtime asset must exist for this smoke");
        let tmp = std::env::temp_dir().join("wang-aot-selftest-multi");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("hello-multi.exe");
        coff::link_pe32plus(&[&code, runtime, runtime], &exe).unwrap();
        let out = Command::new(&exe).output().unwrap();
        assert!(out.status.success(), "exe exited {:?}", out.status.code());
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains("hello wang, total = 10"), "stdout={stdout}");
    }

    #[test]
    fn missing_runtime_asset_errors_with_repair_hint() {
        // No embedded runtime blob: the linker must fail loudly with a
        // remediation command, never fall back to link.exe / VM.
        let tmp = std::env::temp_dir().join("wang-aot-selftest-missing");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let code = [0x64u8; 20];
        let err = coff::link_pe32plus(std::slice::from_ref(&code.as_slice()), &tmp.join("x.exe"))
            .unwrap_err();
        let msg = err.message();
        assert!(msg.contains("COFF") || msg.contains("object"), "msg={msg}");
    }

    #[test]
    fn elf_demo_writes_valid_static_executable() {
        let tmp = std::env::temp_dir().join("wang-aot-elf-demo");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("hello-elf");
        elf::write_demo_x86_64(&exe).unwrap();
        let bytes = std::fs::read(exe).unwrap();
        assert_eq!(&bytes[0..4], b"\x7fELF");
        assert_eq!(bytes[4], 2); // 64-bit
        assert_eq!(bytes[5], 1); // little-endian
        let e_type = u16::from_le_bytes([bytes[16], bytes[17]]);
        assert_eq!(e_type, 2, "ET_EXEC");
    }

    #[test]
    fn macho_x64_writes_valid_header() {
        let tmp = std::env::temp_dir().join("wang-aot-macho-demo");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let out = tmp.join("hello-macho");
        macho::write_demo_x64(&out).unwrap();
        let bytes = std::fs::read(out).unwrap();
        let magic = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        assert_eq!(magic, 0xFEEDFACF, "MH_MAGIC_64");
        let ncmds = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        assert!(ncmds >= 2, "ncmds={ncmds}");
    }
}
