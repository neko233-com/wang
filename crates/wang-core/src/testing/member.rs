//! Prepare the exact checked entry tests for one declared local workspace owner.
use super::{discover_cases_in, filter_test_group, print_summary, run_checked_file, FileStats, SelectedTestFile, TestCase, TestOptions};
use crate::driver::{self, Build};
use crate::project::local_plan::ExplicitMembers;
use crate::source::render_diagnostics;
use std::path::Path;

const MAX_CASES: usize = 512;
const STALE: &str = "E_WORKSPACE_TEST_STALE: selected files or checked source changed during preparation";

pub struct ExcludedMemberCase {
    pub name: String,
    pub module: usize,
    pub reason: &'static str,
}

struct CheckedFile {
    file: SelectedTestFile,
    build: Build,
    cases: Vec<TestCase>,
    excluded: Vec<ExcludedMemberCase>,
}

/// Only the checked preparation below can construct this queue. Listing and
/// execution see the same entry-only cases; execution never discovers again.
pub struct PreparedMemberTests(Vec<CheckedFile>);

pub fn prepare_member_tests(
    root: &Path, member: &str, profile: Option<&str>, group: Option<&str>, filter: Option<&str>,
) -> Result<PreparedMemberTests, String> {
    // A VM test can temporarily change the process CWD. Hold the same
    // read fence as legacy test loading, including relative root admission.
    // This guard ends with preparation; execution may need the write fence.
    let _cwd = super::CWD.read().map_err(|_| "test directory lock poisoned")?;
    let workspace = ExplicitMembers::open(root, member, profile)?;
    let selected = workspace.test_files()?;
    let original = selected.iter().map(|file| file.file.clone()).collect::<Vec<_>>();
    let mut checked = Vec::new();
    let mut count = 0;
    for file in filter_test_group(selected, group)? {
        let project = workspace.project(&file.path);
        let loaded = crate::loader::load_member_test(&project, profile, &workspace)
            .map_err(|errors| render_diagnostics(&errors))?;
        let build = driver::check_loaded(&project, profile, loaded)
            .map_err(|errors| render_diagnostics(&errors))?;
        let program = &build.program;
        let entry = program.modules.get(program.entry).ok_or(STALE)?;
        if entry.source.path != file.path || entry.package_root != project.root {
            return Err(STALE.into());
        }
        let mut excluded = Vec::new();
        let mut cases = discover_cases_in(program, filter, Some(program.entry), |name, module, reason| {
            excluded.push(ExcludedMemberCase { name: name.to_owned(), module, reason });
        }).map_err(|error| format!("{}: {error}", file.file))?;
        count += cases.len() + excluded.len();
        if count > MAX_CASES { return Err("E_WORKSPACE_TEST_LIMIT: too many selected test cases".into()); }
        cases.sort_by(|a, b| a.name.cmp(&b.name));
        excluded.sort_by(|a, b| a.name.cmp(&b.name));
        checked.push(CheckedFile { file, build, cases, excluded });
    }
    // Recheck only known config and exact consumed filesystem sources before
    // returning the in-memory queue. This is not a concurrent editor lock.
    workspace.require_current_config()?;
    if workspace.test_files()?.into_iter().map(|file| file.file).ne(original) {
        return Err(STALE.into());
    }
    for file in &checked {
        for module in &file.build.program.modules {
            let path = &module.source.path;
            if path.starts_with("<wang-stdlib>") { continue; } // embedded stock bytes, never a file
            workspace.validate_source(&module.package_root, path, path)?;
            let current = crate::loader::read_refactor_text(path, module.source.text.len())
                .map_err(|_| STALE)?;
            if current.as_bytes() != module.source.text.as_bytes() { return Err(STALE.into()); }
        }
    }
    Ok(PreparedMemberTests(checked))
}

impl PreparedMemberTests {
    pub fn files(&self) -> impl Iterator<Item = (&SelectedTestFile, &[TestCase], &[ExcludedMemberCase])> {
        self.0.iter().map(|file| (&file.file, file.cases.as_slice(), file.excluded.as_slice()))
    }

    pub fn run(self, verbose: bool, options: TestOptions<'_>) -> Result<(), String> {
        let mut total = FileStats::default();
        if options.strict && !self.0.iter().any(|file| file.cases.iter().any(|case| case.skip_reason.is_none())) {
            return Err("no runnable tests selected".into());
        }
        for CheckedFile { file, build, cases, .. } in self.0 {
            if !options.quiet { println!("== {} ==", file.file); }
            let (stats, report) = run_checked_file(&file.path, build.program, cases, 1, verbose,
                Some(&file.file), options, build.allowed_modules.as_ref())?;
            print!("{report}");
            total.passed += stats.passed;
            total.skipped += stats.skipped;
            total.failed += stats.failed;
            total.total += stats.total;
        }
        print_summary(total);
        if total.failed != 0 { return Err(format!("{} test(s) failed", total.failed)); }
        Ok(())
    }
}
