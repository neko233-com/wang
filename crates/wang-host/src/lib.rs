//! Native host runtime for `.wanglib` business modules.
//!
//! The library is intentionally a `cdylib`: an AOT binary can load it at
//! runtime and delegate a business module to the interpreter without making
//! the AOT binary itself depend on the `wang` CLI. The AOT executable remains
//! native; only the replaceable business module is interpreted.
//!
//! C ABI:
//! - `wang_host_run(path)` — install and run once.
//! - `wang_host_run_watch(path)` — install and watch the file, replacing the
//!   whole module in-process when the archive changes. Schema-incompatible
//!   archives are rejected at load time; the VM rolls back and the old module
//!   keeps serving in the same process.
//! - `wang_host_abi_version()` — ABI version, `1`.

use std::ffi::CStr;
use std::os::raw::c_char;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use wang_core::host::StdHost;
use wang_core::wanglib;
use wang_core::Vm;

pub const ABI_VERSION: u32 = 1;

fn path_from_c(raw: *const c_char) -> Option<PathBuf> {
    if raw.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(raw) }.to_string_lossy();
    if text.is_empty() {
        None
    } else {
        Some(PathBuf::from(text.as_ref()))
    }
}

fn report(message: impl AsRef<str>) {
    eprintln!("[wang-host] {}", message.as_ref());
}

fn open_host(path: &Path) -> Result<wanglib::LibPackage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    wanglib::open_bytes_for_consumer(&bytes, wanglib::ArchiveConsumer::NativePlugin)
}

fn load_and_run(path: &Path, watch: bool) -> i32 {
    let initial = if watch {
        wanglib::ArchiveWatch::open_for_consumer(path, wanglib::ArchiveConsumer::NativePlugin)
            .map(|(package, observer)| (package, Some(observer)))
    } else {
        open_host(path).map(|package| (package, None))
    };
    let (first, observer) = match initial {
        Ok(initial) => initial,
        Err(error) => {
            report(error);
            return 2;
        }
    };
    report(format!(
        "installed {} v{} ({} module(s), entry {})",
        first.name,
        first.display_version(),
        first.program.modules.len(),
        first.entry
    ));
    let mut vm = Vm::new(StdHost::with_args(Vec::new()));
    if let Err(diagnostics) = vm.load(first.program.clone(), false) {
        report(format!("load rejected: {:?}", diagnostics));
        return 3;
    }
    let Some(mut observer) = observer else {
        return run(&mut vm);
    };
    let slot = vm.reload_slot();
    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    thread::scope(|scope| {
        let watcher = thread::Builder::new().name("wang-archive".into()).spawn_scoped(scope, move || {
            report(format!("watching {}; replace it to hot-swap", path.display()));
            let stopping = || !matches!(stopped.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty));
            while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                stopped.recv_timeout(Duration::from_millis(200))
            {
                let next = observer.poll_until_stopped(path, stopping);
                if stopping() { break; }
                match next {
                    Ok(Some(package)) => {
                        report(format!("queued replacement: {} v{}", package.name, package.display_version()));
                        Vm::<StdHost>::publish_reload(&slot, package.program);
                    }
                    Ok(None) => {}
                    Err(error) => report(format!("hot-swap rejected: {error}")),
                }
            }
        });
        let watcher = match watcher {
            Ok(handle) => handle,
            Err(error) => {
                report(format!("cannot start archive watcher: {error}"));
                return 5;
            }
        };
        let code = run(&mut vm);
        drop(stop);
        if watcher.join().is_err() {
            report("archive watcher failed");
            return 5;
        }
        code
    })
}

fn run(vm: &mut Vm<StdHost>) -> i32 {
    match vm.run() {
        Ok(code) => code,
        Err(diagnostics) => {
            report(format!("runtime error: {:?}", diagnostics));
            4
        }
    }
}

/// Install and run a `.wanglib` once.
#[no_mangle]
pub extern "C" fn wang_host_run(path: *const c_char) -> i32 {
    match path_from_c(path) {
        Some(path) => load_and_run(&path, false),
        None => {
            report("null path");
            1
        }
    }
}

/// Install and run a `.wanglib`, watching the archive for whole-module
/// replacement. The old module is unloaded and the new program is installed
/// in the same VM.
#[no_mangle]
pub extern "C" fn wang_host_run_watch(path: *const c_char) -> i32 {
    match path_from_c(path) {
        Some(path) => load_and_run(&path, true),
        None => {
            report("null path");
            1
        }
    }
}

#[no_mangle]
pub extern "C" fn wang_host_abi_version() -> u32 {
    ABI_VERSION
}
