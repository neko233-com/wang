//! Native-backend test runner for `wang test --native`.
//!
//! Discovers `*.test.wang` files, compiles each one with
//! [`wang_aot::build_test_bin`] (Cranelift native, no interpreter fallback),
//! runs the produced binary and reports per-case `ok` / `FAILED` lines.
//!
//! Files the native backend cannot compile are counted as `unsupported`, not
//! as failures; only a real test assertion failure (or a non-zero exit from a
//! produced binary) makes the runner exit non-zero.
//!
//! Limitation for this slice: cases run sequentially inside one native
//! process; the `jobs` argument is accepted for CLI parity but ignored.

use std::path::{Path, PathBuf};
use std::process::Command;

use wang_core::driver;
use wang_core::source::render_diagnostics;

/// Per-file scratch root. Lives outside the source tree so that the runner
/// never pollutes the checkout regardless of CWD; each source file gets its
/// own subdir keyed by an FNV hash of its absolute path, so parallel files
/// never share a directory.
fn scratch_root() -> PathBuf {
    std::env::temp_dir().join("wang-native-tests")
}

fn scratch_dir(file: &Path, label: &str) -> PathBuf {
    let abs = file
        .canonicalize()
        .unwrap_or_else(|_| file.to_path_buf());
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in abs.as_os_str().to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    scratch_root().join(format!("{}-{:08x}", sanitize_file(label), hash as u32))
}

fn clean_dir(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

/// Kill a stray leftover native test executable by image name.
///
/// A previous run that kept its scratch dir for debugging can still have the
/// old `.exe` alive (e.g. a spinning reader worker). On the next pass the
/// linker cannot overwrite the locked PE (`os error 32`). Sending a terminate
/// signal by image name, then clearing the directory, unblocks the rebuild.
/// Failure to find the image is expected and ignored.
fn kill_image(exe_name: &str) {
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", exe_name])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// Run discovered test files through the native AOT backend.
///
/// Output mirrors the interpreter runner: the native binary prints
/// `test <name> ... ok` / `test <name> ... FAILED`; this module adds the
/// file-level `unsupported` classification and the final summary line.
pub fn run(
    path: &Path,
    filter: Option<&str>,
    _jobs: usize,
    verbose: bool,
) -> Result<(), String> {
    let files = wang_core::testing::discover_test_files(path)?;
    if files.is_empty() {
        println!("no *.test.wang files found");
        return Ok(());
    }

    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut unsupported = 0usize;
    let mut attempted = 0usize;

    for file in &files {
        let label = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| file.to_string_lossy().into_owned());

        let build = match driver::build(file) {
            Ok(build) => build,
            Err(diags) => {
                unsupported += 1;
                attempted += 1;
                println!("native: {label} unsupported: cannot parse/check");
                eprintln!("{}", render_diagnostics(&diags));
                continue;
            }
        };

        if let Some(filter) = filter {
            let has_match = build.program.reflection.functions.iter().any(|meta| {
                meta.annotations
                    .iter()
                    .any(|a| a.name == "test" || a.name == "Test")
                    && meta.name.contains(filter)
            });
            if !has_match {
                continue;
            }
        }

        let dir = scratch_dir(file, &label);
        let exe_name = format!("{}.exe", sanitize_file(&label));
        // Clear any debris from a prior pass before linking: a kept-and-still
        // running old exe holds its PE open and makes the next link fail with
        // `os error 32` (sharing violation).
        kill_image(&exe_name);
        clean_dir(&dir);

        let exe = match wang_aot::build_test_bin(&build, &dir) {
            Ok(exe) => exe,
            Err(error) => {
                if matches!(
                    error.kind(),
                    wang_aot::AotErrorKind::UnsupportedFeature
                ) {
                    // Drop any half-written object / exe left by the failed build;
                    // the runner never keeps partial native artifacts around.
                    clean_dir(&dir);
                    unsupported += 1;
                    attempted += 1;
                    println!("native: {label} unsupported: {error}");
                    continue;
                }
                // A non-feature failure is most often a transient file lock on
                // the scratch exe. Kill the stray image, wipe the dir and retry
                // once before treating it as a real build error.
                kill_image(&exe_name);
                clean_dir(&dir);
                match wang_aot::build_test_bin(&build, &dir) {
                    Ok(exe) => exe,
                    Err(second) => {
                        clean_dir(&dir);
                        return Err(format!("native AOT build failed for {label}: {second}"));
                    }
                }
            }
        };

        attempted += 1;
        let output = Command::new(&exe)
            .output()
            .map_err(|e| format!("cannot run {}: {}", exe.display(), e))?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

        let mut file_failed = false;
        for line in stdout.lines() {
            if line.contains("... FAILED") {
                failed += 1;
                file_failed = true;
            } else if line.contains("... ok") {
                passed += 1;
            }
        }
        if !output.status.success() && !file_failed {
            failed += 1;
            file_failed = true;
            // The binary died without printing a `... FAILED` line: an abort,
            // stack overflow or hard crash. Report the raw status so the
            // failure is attributable instead of looking like a bare count.
            eprintln!(
                "native: {label} exited with {} without reporting a failed case",
                output.status
            );
        }

        if verbose {
            print!("{stdout}");
            if !stderr.is_empty() {
                eprint!("{stderr}");
            }
        } else if !stderr.is_empty() {
            eprintln!("{stderr}");
        }
        if file_failed {
            // Keep the scratch dir for a failing file so the produced binary
            // can be re-run under a debugger; successes never leave debris.
            eprintln!("native: artifacts kept at {}", dir.display());
        } else {
            clean_dir(&dir);
        }
        let _ = file_failed;
    }

    println!(
        "native: {passed} passed, {failed} failed, {unsupported} unsupported, {attempted} file(s)"
    );

    if failed > 0 {
        Err(format!("{failed} native test(s) failed"))
    } else {
        Ok(())
    }
}

fn sanitize_file(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "wang-test".to_string()
    } else {
        out
    }
}
