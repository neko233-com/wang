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

fn result_row(line: &str) -> Option<(&str, &str)> {
    let (name, status) = line.strip_prefix("test ")?.rsplit_once(" ... ")?;
    matches!(status, "ok" | "FAILED").then_some((name, status))
}

// Presentation only, after checking the raw stream. The runtime's record
// separator closes an unterminated user line. Remove only the last separator
// immediately before a result, not the user's own trailing whitespace.
fn display_stdout(stdout: &str) -> String {
    let mut visible = String::with_capacity(stdout.len());
    for line in stdout.split_inclusive('\n') {
        if line.lines().next().and_then(result_row).is_some() {
            for boundary in ["\x1ewang-test/1\n", "\x1ewang-test/1\r\n"] {
                if visible.ends_with(boundary) {
                    visible.truncate(visible.len() - boundary.len());
                    if !visible.is_empty() && !visible.ends_with('\n') {
                        visible.push('\n');
                    }
                    break;
                }
            }
        }
        visible.push_str(line);
    }
    visible
}

// The runtime prints one terminal status per selected entry, including when
// a test assertion fails. Never infer success from an arbitrary substring.
fn check_results(stdout: &str, entries: &[(String, String)]) -> Result<(usize, usize), String> {
    let mut seen = 0;
    let mut failed = 0;
    for line in stdout.lines() {
        let Some((name, status)) = result_row(line) else {
            continue;
        };
        if entries.get(seen).map(|(_, n)| n.as_str()) != Some(name) {
            return Err(format!("unexpected native result: {name}"));
        }
        seen += 1;
        failed += usize::from(status == "FAILED");
    }
    if seen != entries.len() {
        return Err(format!(
            "incomplete native results: {seen}/{}",
            entries.len()
        ));
    }
    Ok((seen - failed, failed))
}

fn run_file(
    file: &Path,
    filter: Option<&str>,
    verbose: bool,
    options: TestOptions<'_>,
    runtime: &wang_aot::NativeTestRuntime,
) -> Result<Report, String> {
    let build = testing::build_test(file, options.profile)?;
    let entries = wang_aot::select_tests(&build.program, filter)?;
    if entries.is_empty() {
        return Ok(Report::default());
    }
    let dir = scratch_dir()?;
    let mut report = Report {
        attempted: 1,
        ..Report::default()
    };
    let exe = match wang_aot::build_selected_tests_with_runtime(&build, &dir, filter, runtime) {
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
    let output = Command::new(&exe)
        .output()
        .map_err(|e| format!("cannot run {}: {e}", exe.display()))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let (passed, failed) = check_results(&stdout, &entries).map_err(|reason| {
        format!(
            "{reason} ({}); {stderr}\nartifacts kept at {}",
            output.status,
            dir.display()
        )
    })?;
    report.passed = passed;
    report.failed = failed;
    report.stderr = stderr.into_owned();
    if !output.status.success() && failed == 0 {
        report.failed += 1;
        report.stderr.push_str(&format!(
            "native: {} exited with {}\n",
            file.display(),
            output.status
        ));
    }
    if verbose || report.failed != 0 {
        report.stdout = display_stdout(&stdout);
    }
    if report.failed == 0 {
        let _ = std::fs::remove_dir_all(&dir);
    } else {
        report
            .stderr
            .push_str(&format!("native: artifacts kept at {}\n", dir.display()));
    }
    Ok(report)
}

pub fn run(
    files: &[PathBuf],
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
    options: TestOptions<'_>,
) -> Result<(), String> {
    if files.is_empty() && !options.strict {
        println!("no *.test.wang files found");
        return Ok(());
    }
    let runtime = wang_aot::NativeTestRuntime::default();
    let results = testing::parallel_files(files, jobs, |file| {
        run_file(file, filter, verbose, options, &runtime)
    })?;
    let (mut passed, mut failed, mut unsupported, mut attempted) = (0, 0, 0, 0);
    for (index, result) in results {
        match result {
            Ok(report) => {
                attempted += report.attempted;
                passed += report.passed;
                failed += report.failed;
                unsupported += report.unsupported;
                if verbose && report.attempted > 0 {
                    println!("== {} ==", files[index].display());
                }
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
    println!(
        "native: {passed} passed, {failed} failed, {unsupported} unsupported, {attempted} file(s)"
    );
    if failed > 0 {
        Err(format!("{failed} native test(s) failed"))
    } else if options.strict && (unsupported > 0 || passed == 0) {
        Err(format!(
            "incomplete native suite: {passed} passed, {unsupported} unsupported"
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_frames_do_not_own_user_lines_or_relax_result_checks() {
        let entries = vec![
            ("one".into(), "alpha".into()),
            ("two".into(), "beta".into()),
        ];
        let frame = "\x1ewang-test/1\n";
        let pass = "test alpha ... ok\n";
        let fail = "test beta ... FAILED\n";
        for (text, expected) in [
            ("", ""),
            ("progress", "progress\n"),
            ("progress  ", "progress  \n"),
            ("value\n\n", "value\n\n"),
            ("\r\n\r\n", "\r\n\r\n"),
            (frame, frame),
        ] {
            let raw = format!("{text}{frame}{pass}尾声{frame}{fail}");
            assert_eq!(check_results(&raw, &entries), Ok((1, 1)));
            assert_eq!(
                display_stdout(&raw),
                format!("{expected}{pass}尾声\n{fail}")
            );
        }
        let legacy = format!("\n{pass}note\n\n{fail}");
        assert_eq!(check_results(&legacy, &entries), Ok((1, 1)));
        assert_eq!(display_stdout(&legacy), legacy);
        assert_eq!(
            display_stdout("one\x1ewang-test/1\r\ntest alpha ... ok\r\n"),
            "one\ntest alpha ... ok\r\n"
        );
        for invalid in [
            format!("noise{pass}{fail}"),
            format!("{frame}{pass}"),
            format!("{frame}{fail}{frame}{pass}"),
            format!("{frame}{pass}{frame}{pass}{frame}{fail}"),
        ] {
            assert!(check_results(&invalid, &entries).is_err(), "{invalid}");
        }
    }

    #[test]
    fn detects_partial_duplicate_and_unexpected_results() {
        let expected = vec![("key".into(), "alpha".into())];
        assert!(check_results("noise ... ok\n", &expected).is_err());
        assert!(check_results("test beta ... ok\n", &expected).is_err());
        assert!(check_results("test alpha ... ok\ntest alpha ... ok\n", &expected).is_err());
        assert_eq!(
            check_results("test alpha ... FAILED\n", &expected),
            Ok((0, 1))
        );
    }
}
