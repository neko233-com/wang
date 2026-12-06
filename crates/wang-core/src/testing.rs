use std::path::Path;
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
}

struct TestResult {
    name: String,
    passed: bool,
    elapsed_ms: u128,
    output: String,
    error: String,
}

pub fn run_tests(
    path: &Path,
    filter: Option<&str>,
    jobs: usize,
    verbose: bool,
) -> Result<(), String> {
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
        });
    }

    if cases.is_empty() {
        println!("no `@test` functions found");
        return Ok(());
    }

    let total = cases.len();
    let jobs = jobs.max(1).min(total);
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
        if result.passed {
            println!("test {} ... ok ({} ms)", result.name, result.elapsed_ms);
        } else {
            failed += 1;
            println!("test {} ... FAILED ({} ms)", result.name, result.elapsed_ms);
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

    println!(
        "\nresult: {} passed, {} failed, {} total",
        total - failed,
        failed,
        total
    );
    if failed == 0 {
        Ok(())
    } else {
        Err(format!("{} test(s) failed", failed))
    }
}
