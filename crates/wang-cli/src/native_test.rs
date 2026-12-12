//! One isolated AOT executable per test file. Compile and run at most -j
//! files concurrently, then report them in stable discovery order.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use wang_core::testing::{self, TestOptions};

#[derive(Default)]
struct Report {
    passed: usize,
    failed: usize,
    unsupported: usize,
    attempted: usize,
    stdout: String,
    stderr: String,
}

fn scratch_dir() -> Result<PathBuf, String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join("wang-native-tests");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    loop {
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = root.join(format!("{}-{sequence}", std::process::id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
}

// The runtime prints one terminal status per selected entry, including when
// a test assertion fails. Never infer success from an arbitrary substring.
fn check_results(stdout: &str, entries: &[(String, String)]) -> Result<(usize, usize), String> {
    let mut seen = 0;
    let mut failed = 0;
    for line in stdout.lines() {
        let Some(line) = line.strip_prefix("test ") else { continue };
        let Some((name, status)) = line.rsplit_once(" ... ") else { continue };
        if !matches!(status, "ok" | "FAILED") { continue; }
        if entries.get(seen).map(|(_, n)| n.as_str()) != Some(name) {
            return Err(format!("unexpected native result: {name}"));
        }
        seen += 1;
        failed += usize::from(status == "FAILED");
    }
    if seen != entries.len() {
        return Err(format!("incomplete native results: {seen}/{}", entries.len()));
    }
    Ok((seen - failed, failed))
}

fn run_file(file: &Path, filter: Option<&str>, verbose: bool, options: TestOptions<'_>) -> Result<Report, String> {
    let build = testing::build_test(file, options.profile)?;
    let entries = wang_aot::select_tests(&build.program, filter);
    if entries.is_empty() { return Ok(Report::default()); }
    let dir = scratch_dir()?;
    let mut report = Report { attempted: 1, ..Report::default() };
    let exe = match wang_aot::build_selected_tests(&build, &dir, filter) {
        Ok(exe) => exe,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            if matches!(e.kind(), wang_aot::AotErrorKind::UnsupportedFeature) {
                report.unsupported = 1;
                report.stdout = format!("native: {} unsupported: {e}\n", file.display());
                return Ok(report);
            }
            return Err(format!("native AOT build failed: {e}"));
        }
    };
    let output = Command::new(&exe).output()
        .map_err(|e| format!("cannot run {}: {e}", exe.display()))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let (passed, failed) = check_results(&stdout, &entries).map_err(|reason|
        format!("{reason} ({}); {stderr}\nartifacts kept at {}", output.status, dir.display()))?;
    report.passed = passed;
    report.failed = failed;
    report.stderr = stderr.into_owned();
    if !output.status.success() && failed == 0 {
        report.failed += 1;
        report.stderr.push_str(&format!("native: {} exited with {}\n", file.display(), output.status));
    }
    if verbose || report.failed != 0 {
        report.stdout = stdout.into_owned();
    }
    if report.failed == 0 {
        let _ = std::fs::remove_dir_all(&dir);
    } else {
        report.stderr.push_str(&format!("native: artifacts kept at {}\n", dir.display()));
    }
    Ok(report)
}

pub fn run(
    path: &Path, filter: Option<&str>, jobs: usize, verbose: bool, options: TestOptions<'_>,
) -> Result<(), String> {
    let files = testing::selected_files(path, options.group)?;
    if files.is_empty() && !options.strict {
        println!("no *.test.wang files found");
        return Ok(());
    }
    let next = AtomicUsize::new(0);
    let mut results = std::thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..jobs.max(1).min(files.len()) {
            workers.push(scope.spawn(|| {
                let mut batch = Vec::new();
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(file) = files.get(index) else { break };
                    batch.push((index, run_file(file, filter, verbose, options)));
                }
                batch
            }));
        }
        let mut reports = Vec::with_capacity(files.len());
        for worker in workers {
            reports.extend(worker.join().map_err(|_| "native worker panicked")?);
        }
        Ok::<_, String>(reports)
    })?;
    results.sort_unstable_by_key(|(index, _)| *index);
    let (mut passed, mut failed, mut unsupported, mut attempted) = (0, 0, 0, 0);
    for (index, result) in results {
        match result {
            Ok(report) => {
                attempted += report.attempted;
                passed += report.passed;
                failed += report.failed;
                unsupported += report.unsupported;
                if verbose && report.attempted > 0 { println!("== {} ==", files[index].display()); }
                print!("{}", report.stdout);
                eprint!("{}", report.stderr);
            }
            Err(message) => {
                failed += 1;
                attempted += 1;
                eprintln!("native: {}: {message}", files[index].display());
            }
        }
    }
    println!("native: {passed} passed, {failed} failed, {unsupported} unsupported, {attempted} file(s)");
    if failed > 0 {
        Err(format!("{failed} native test(s) failed"))
    } else if options.strict && (unsupported > 0 || passed == 0) {
        Err(format!("incomplete native suite: {passed} passed, {unsupported} unsupported"))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_partial_duplicate_and_unexpected_results() {
        let expected = vec![("key".into(), "alpha".into())];
        assert!(check_results("noise ... ok\n", &expected).is_err());
        assert!(check_results("test beta ... ok\n", &expected).is_err());
        assert!(check_results("test alpha ... ok\ntest alpha ... ok\n", &expected).is_err());
        assert_eq!(check_results("test alpha ... FAILED\n", &expected), Ok((0, 1)));
    }
}
