//! In-tree static linker (zero host toolchain on the target machine).
//!
//! Stage 2 vertical slice: Windows x86-64 PE32+ only. The linker reads the
//! Cranelift code object and the embedded freestanding runtime object, merges
//! sections, resolves symbols, applies the relocations the hello subset uses,
//! and writes a PE32+ executable that imports only kernel32. It never shells out
//! to `cl`/`cc`/`lld`/`link`; an unsupported target or unresolved symbol
//! surfaces as [`crate::AotErrorKind::LinkerInternal`] or
//! [`crate::AotErrorKind::UnsupportedFeature`] with no partial artifact.
//!
//! Other targets (Linux ELF, macOS Mach-O, ARM64) are `[blocked]`; see
//! `docs/aot-cranelift.md` §8.5.

mod coff;

use std::path::{Path, PathBuf};

use target_lexicon::{OperatingSystem, Triple};

use crate::AotError;

/// Embedded freestanding runtime object (Windows x86-64, precompiled at dev/CI
/// time with `/Zl /GS- /DWANG_FREESTANDING`). The target machine needs no C
/// compiler; `wang` only links. Regenerate when `runtime.c` changes:
/// see §8.5 / stage-3 CI precompile plan.
const RUNTIME_X64_WINDOWS: &[u8] =
    include_bytes!("../../assets/runtime-fs-x64-windows.obj");

/// Link `code_obj` into a native PE32+ executable at `exe`.
///
/// The embedded freestanding runtime object supplies every `wang_*` helper and
/// the `mainCRTStartup` entry stub.
pub fn self_link(
    code_obj: &Path,
    exe: &Path,
    target: &Triple,
) -> Result<PathBuf, AotError> {
    if target.operating_system != OperatingSystem::Windows
        || target.architecture != target_lexicon::Architecture::X86_64
    {
        return Err(AotError::unsupported(format!(
            "in-tree linker currently supports Windows x86-64 only; `{}` is blocked",
            target
        )));
    }

    let code_bytes = std::fs::read(code_obj).map_err(|e| {
        AotError::config(format!("cannot read code object {}: {}", code_obj.display(), e))
    })?;

    coff::link_pe32plus(&code_bytes, RUNTIME_X64_WINDOWS, exe).map_err(|e| {
        AotError::linker_internal(format!("self-link failed for {}: {}", code_obj.display(), e))
    })?;

    Ok(exe.to_path_buf())
}

#[cfg(test)]
mod selflink_test {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    #[test]
    fn self_link_hello_runs() {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let obj = PathBuf::from(manifest).join("../../build/inspect/hello.obj");
        if !obj.exists() {
            eprintln!("{} missing; skipping self-link smoke", obj.display());
            return;
        }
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
}
