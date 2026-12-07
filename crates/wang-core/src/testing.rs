use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::driver::build;
use crate::host::BufferHost;
use crate::source::render_diagnostics;
use crate::value::Value;
use crate::Vm;

struct TestCase {
    name: String,
    module: usize,
    skipped: bool,
}

struct TestResult {
    name: String,
    passed: bool,
    skipped: bool,
    elapsed_ms: u128,
    output: String,
    error: String,
}

/// Per-file aggregated counters returned to the directory-mode driver.
#[derive(Default, Clone, Copy)]
struct FileStats {
    passed: usize,
    skipped: usize,
    failed: usize,
    total: usize,
}

/// Directory names that test discovery never recurses into.
const SKIPPED_DIR_NAMES: [&str; 6] = [
    "target",
    "build",
    "dist",
    "node_modules",
    ".git",
    ".worktrees",
];

fn skipped_dir(name: &str) -> bool {
    SKIPPED_DIR_NAMES.contains(&name) || name.starts_with("build-")
}

/// Recursively collect `*.test.wang` files under `root`.
///
/// - `root` is a file: returns that file verbatim (single-file backward
///   compatibility, suffix not enforced).
/// - `root` is a directory: walks recursively, skipping `target`, `build`,
///   `build-*`, `dist`, `node_modules`, `.git`, `.worktrees`; results are
///   sorted by path string and deduplicated.
pub fn discover_test_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    if !root.exists() {
        return Err(format!("path not found: {}", root.display()));
    }
    if root.is_file() {
        return Ok(vec![root.to_path_buf()]);
    }
    let mut out = Vec::new();
    walk_dir(root, &mut out)?;
    out.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
    out.dedup();
    Ok(out)
}

fn walk_dir(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("cannot read directory {}: {}", dir.display(), e))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("directory entry error: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if skipped_dir(&name) {
                continue;
            }
            walk_dir(&path, out)?;
        } else {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".test.wang") {
                out.push(path);
            }
        }
    }
    Ok(())
}

fn relative_label(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).unwrap_or(file);
    rel.to_string_lossy().replace('\\', "/")
}

pub fn run_tests(
    path: &Path,
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
) -> Result<(), String> {
    let files = discover_test_files(path)?;

    // Single-file mode: keep the historical output shape exactly.
    if path.is_file() {
        let (stats, _) = run_one_file(&files[0], filter, jobs, verbose, None)?;
        if stats.total > 0 {
            print_summary(stats);
        }
        return if stats.failed == 0 {
            Ok(())
        } else {
            Err(format!("{} test(s) failed", stats.failed))
        };
    }

    if files.is_empty() {
        println!("no *.test.wang files found");
        return Ok(());
    }

    let mut total = FileStats::default();
    let mut any_failed = false;

    for file in &files {
        let label = relative_label(path, file);
        println!("== {} ==", label);
        match run_one_file(file, filter, jobs, verbose, Some(&label)) {
            Ok((stats, _)) => {
                total.passed += stats.passed;
                total.skipped += stats.skipped;
                total.failed += stats.failed;
                total.total += stats.total;
                if stats.failed > 0 {
                    any_failed = true;
                }
            }
            Err(err) => {
                any_failed = true;
                total.failed += 1;
                total.total += 1;
                eprintln!("{err}");
                println!("test {} ... FAILED (build)", label);
            }
        }
    }

    print_summary(total);
    if any_failed {
        Err(format!("{} test(s) failed", total.failed))
    } else {
        Ok(())
    }
}

fn print_summary(stats: FileStats) {
    println!(
        "\nresult: {} passed, {} skipped, {} failed, {} total",
        stats.passed, stats.skipped, stats.failed, stats.total
    );
}

#[allow(clippy::too_many_arguments)]
fn run_one_file(
    path: &Path,
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
    prefix: Option<&str>,
) -> Result<(FileStats, Vec<TestResult>), String> {
    let build = build(path).map_err(|diags| render_diagnostics(&diags))?;
    let program = build.program.clone();

    let mut cases = Vec::new();
    for meta in &program.reflection.functions {
        let is_test = meta
            .annotations
            .iter()
            .any(|a| a.name == "test" || a.name == "Test");
        if !is_test {
            continue;
        }
        if let Some(filter) = filter {
            if !meta.name.contains(filter) {
                continue;
            }
        }
        let Some(f) = program.functions.get(&meta.key) else {
            continue;
        };
        let skip = meta.annotations.iter().find(|a| {
            a.name == "skip" || a.name == "Skip" || a.name == "ignore" || a.name == "Ignore"
        });
        if skip.is_some() {
            cases.push(TestCase {
                name: meta.name.clone(),
                module: f.module,
                skipped: true,
            });
            continue;
        }
        if !f.params.is_empty() {
            eprintln!(
                "[wang] skipping `{}`: test functions must take no parameters",
                meta.name
            );
            continue;
        }
        if f.is_extern || f.body.is_none() {
            eprintln!("[wang] skipping `{}`: test function has no body", meta.name);
            continue;
        }
        cases.push(TestCase {
            name: meta.name.clone(),
            module: f.module,
            skipped: false,
        });
    }

    let label = |name: &str| match prefix {
        Some(prefix) => format!("{prefix}::{name}"),
        None => name.to_string(),
    };

    if cases.is_empty() {
        match prefix {
            Some(label) => println!("no tests in {label}"),
            None => println!("no `@test` functions found"),
        }
        return Ok((FileStats::default(), Vec::new()));
    }

    let skipped = cases.iter().filter(|case| case.skipped).count();
    let total = cases.len();
    let jobs = jobs.max(1).min(total.saturating_sub(skipped).max(1));
    println!("running {} test(s) with {} thread(s)", total, jobs);

    let queue = Arc::new(Mutex::new(cases));
    let results = Arc::new(Mutex::new(Vec::<TestResult>::new()));
    let mut handles = Vec::new();
    for _ in 0..jobs {
        let queue = queue.clone();
        let results = results.clone();
        let program = program.clone();
        handles.push(std::thread::spawn(move || loop {
            let case = {
                let mut queue = queue.lock().unwrap();
                queue.pop()
            };
            let Some(case) = case else {
                break;
            };
            if case.skipped {
                results.lock().unwrap().push(TestResult {
                    name: case.name,
                    passed: true,
                    skipped: true,
                    elapsed_ms: 0,
                    output: String::new(),
                    error: String::new(),
                });
                continue;
            }
            let started = Instant::now();
            let mut vm = Vm::new(BufferHost::new());
            let (passed, error) = match vm.load(program.clone(), false) {
                Ok(()) => match vm.run_function(case.module, &case.name, Vec::<Value>::new()) {
                    Ok(_) => (true, String::new()),
                    Err(diags) => (false, render_diagnostics(&diags)),
                },
                Err(diags) => (false, render_diagnostics(&diags)),
            };
            let elapsed_ms = started.elapsed().as_millis();
            let out = vm.host().out.clone();
            let err = vm.host().err.clone();
            let output = format!("{}{}", out, err);
            results.lock().unwrap().push(TestResult {
                name: case.name,
                passed,
                skipped: false,
                elapsed_ms,
                output,
                error,
            });
        }));
    }
    for handle in handles {
        let _ = handle.join();
    }

    let mut results = results.lock().unwrap().drain(..).collect::<Vec<_>>();
    results.sort_by(|a, b| a.name.cmp(&b.name));

    let mut failed = 0;
    for result in &results {
        let display = label(&result.name);
        if result.skipped {
            println!("test {display} ... skipped");
        } else if result.passed {
            println!("test {display} ... ok ({} ms)", result.elapsed_ms);
        } else {
            failed += 1;
            println!("test {display} ... FAILED ({} ms)", result.elapsed_ms);
            if !result.error.is_empty() {
                eprintln!("{}", result.error);
            }
        }
        if verbose && !result.output.is_empty() {
            print!("{}", result.output);
            if !result.output.ends_with('\n') {
                println!();
            }
        }
    }

    let stats = FileStats {
        passed: total - failed - skipped,
        skipped,
        failed,
        total,
    };
    Ok((stats, results))
}
