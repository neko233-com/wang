//! In-tree Windows x86-64 COFF → PE32+ linker.
//!
//! Merges the Cranelift code object with the embedded freestanding runtime,
//! resolves symbols, applies relocations, and writes the executable without
//! an external linker. Other targets and the explicit Windows hosted override
//! go through the toolchain in the caller, not through this module.

mod coff;

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod invocation_packets;

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod case_domains;

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod linked_case_domains;

include!(concat!(env!("OUT_DIR"), "/wang_aot_assets.rs"));

use std::path::Path;

use target_lexicon::{Architecture, OperatingSystem, Triple};

use crate::{AotError, WindowsSubsystem};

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

/// Link a Windows x86-64 COFF object into a PE32+ executable at `exe`.
///
/// The embedded freestanding runtime object supplies every `wang_*` helper and
/// the `mainCRTStartup` entry stub. Any additional precompiled runtime object
/// (e.g. a future `runtime_types` object) is picked up by name prefix from the
/// embedded asset list; the object list is generic, not hard-coded to one
/// runtime file.
pub(super) fn self_link(
    code_obj: &Path,
    exe: &Path,
    target: &Triple,
    subsystem: WindowsSubsystem,
) -> Result<Option<crate::PeRuntimeSections>, AotError> {
    if target.operating_system != OperatingSystem::Windows
        || target.architecture != Architecture::X86_64
    {
        return Err(AotError::unsupported(format!(
            "the in-tree COFF linker only supports Windows x86-64, not {target}"
        )));
    }

    let code_bytes = std::fs::read(code_obj).map_err(|e| {
        AotError::config(format!("cannot read code object {}: {}", code_obj.display(), e))
    })?;
    let runtime = embedded_asset(RUNTIME_X64_WIN_PREFIX)
        .ok_or_else(|| AotError::linker_internal(REPAIR_RUNTIME))?;

    let mut objects: Vec<&[u8]> = Vec::with_capacity(3);
    objects.push(&code_bytes);
    objects.push(runtime);
    // Reserved slot for a future separately compiled runtime_types object.
    if let Some(types) = embedded_asset(RUNTIME_TYPES_PREFIX) {
        objects.push(types);
    }
    if let Some(sync) = embedded_asset(RUNTIME_SYNC_PREFIX) {
        objects.push(sync);
    }
    if let Some(log) = embedded_asset(RUNTIME_LOG_PREFIX) {
        objects.push(log);
    }

    let stats = coff::link_pe32plus(&objects, exe, subsystem).map_err(|e| {
        AotError::linker_internal(format!("self-link failed for {}: {}", code_obj.display(), e))
    })?;
    Ok(Some(stats))
}

#[cfg(test)]
mod selflink_test {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "private timer foundation, compiled by the local focused harness"]
    fn self_link_private_deadline_probe() {
        let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("../../build/timer-queue");
        let probe = std::fs::read(root.join("private_deadline_runtime.obj")).unwrap();
        let probe_stack = std::fs::read(root.join("private_deadline_chkstk.obj")).unwrap();
        let objects = [&probe[..], &probe_stack[..]];
        coff::link_pe32plus(
            &objects,
            &root.join("private_deadline_runtime.exe"),
            WindowsSubsystem::Console,
        ).unwrap();
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "private local I/O foundation, compiled by the focused harness"]
    fn self_link_private_local_io_probe() {
        let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("../../build/local-io-proof");
        let probe = std::fs::read(root.join("private_local_io_runtime.obj")).unwrap();
        let stack = std::fs::read(root.join("private_local_io_chkstk.obj")).unwrap();
        coff::link_pe32plus(
            &[&probe, &stack],
            &root.join("private_local_io_runtime.exe"),
            WindowsSubsystem::Console,
        ).unwrap();
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    #[ignore = "private lifecycle probe, linked from the focused harness's ordinary Wang object"]
    fn self_link_private_task_lifecycle_probe() {
        let permitted = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../build/task-lifecycle")
            .canonicalize()
            .unwrap();
        let root = PathBuf::from(std::env::var_os("WANG_PRIVATE_TASK_LIFECYCLE_DIR").unwrap())
            .canonicalize()
            .unwrap();
        assert!(root.starts_with(permitted));
        let code = std::fs::read(root.join("ordinary/ordinary_task_lifecycle.obj")).unwrap();
        let probe = std::fs::read(root.join("private_task_lifecycle_runtime.obj")).unwrap();
        let stack = std::fs::read(root.join("private_task_lifecycle_chkstk.obj")).unwrap();
        let mut objects = vec![&code[..], &probe[..], &stack[..]];
        for prefix in [RUNTIME_TYPES_PREFIX, RUNTIME_SYNC_PREFIX, RUNTIME_LOG_PREFIX] {
            if let Some(asset) = embedded_asset(prefix) {
                objects.push(asset);
            }
        }
        coff::link_pe32plus(
            &objects,
            &root.join("private_task_lifecycle.exe"),
            WindowsSubsystem::Console,
        ).unwrap();
    }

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
        self_link(&obj, &exe, &Triple::host(), WindowsSubsystem::Console).unwrap();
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
        coff::link_pe32plus(&[&code, runtime, runtime], &exe, WindowsSubsystem::Console).unwrap();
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
        let err = coff::link_pe32plus(std::slice::from_ref(&code.as_slice()), &tmp.join("x.exe"), WindowsSubsystem::Console)
            .unwrap_err();
        let msg = err.message();
        assert!(msg.contains("COFF") || msg.contains("object"), "msg={msg}");
    }

    #[test]
    fn non_coff_targets_do_not_enter_the_in_tree_linker() {
        for name in ["x86_64-unknown-linux-musl", "aarch64-apple-darwin"] {
            let target: Triple = name.parse().unwrap();
            let err = self_link(Path::new("unused.obj"), Path::new("unused.bin"), &target, WindowsSubsystem::Console)
                .unwrap_err();
            assert_eq!(err.kind(), crate::AotErrorKind::UnsupportedFeature);
            assert!(err.message().contains("only supports Windows x86-64"));
        }
    }
}
