//! Nondefault filesystem proof bridge for Win64 MSVC AOT libtests only.
use std::path::Path;

use super::{check_loaded_with_executor, Build};
use crate::ast::{ExprId, Item, Stmt};
use crate::checker::ExecutorProfile;
use crate::ir::CheckedTypedDeadline;
use crate::manifest::Project;
use crate::source::Diagnostic;
use crate::{loader, Span};

/// The original fresh, immutable Build and its exact deadline certificate.
/// Neither a caller-built Build nor a legacy source/VM/archive token can
/// construct this value. This token does not itself authorize execution.
#[doc(hidden)]
pub struct FreestandingWin64DeadlineFixture {
    build: Build,
    proof: CheckedTypedDeadline,
}

/// Observation of the certificate, not a capability. IDs are meaningful only
/// in the exact Build borrowed alongside this view.
#[doc(hidden)]
pub struct Win64DeadlineFixtureSites<'a> {
    pub owner_entry: &'a str,
    pub worker: &'a str,
    pub launch: ExprId,
    pub target: ExprId,
    pub capture: ExprId,
    pub root_await: ExprId,
    pub producer: ExprId,
    pub duration: ExprId,
    pub worker_await: ExprId,
    pub join: ExprId,
    pub receiver: ExprId,
    pub assertion: ExprId,
    pub condition: ExprId,
    pub returned: ExprId,
}

impl FreestandingWin64DeadlineFixture {
    pub fn checked(&self) -> (&Build, Win64DeadlineFixtureSites<'_>) {
        let p = &self.proof;
        (&self.build, Win64DeadlineFixtureSites {
            owner_entry: &p.owner_entry,
            worker: &p.worker,
            launch: p.launch,
            target: p.target,
            capture: p.capture,
            root_await: p.root_await,
            producer: p.producer,
            duration: p.duration,
            worker_await: p.worker_await,
            join: p.join,
            receiver: p.receiver,
            assertion: p.assertion,
            condition: p.condition,
            returned: p.returned,
        })
    }
}

/// Check one explicit authored .wang file without cache, package resolution
/// or a caller-provided checked graph. Only the fixture executor can consume
/// its checked AfterMs admission; no ordinary route calls this constructor.
#[doc(hidden)]
pub fn build_freestanding_win64_deadline_fixture(
    path: &Path,
) -> Result<FreestandingWin64DeadlineFixture, Vec<Diagnostic>> {
    if std::env::var_os("WANG_AOT_CC").is_some() || !path.is_file()
        || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("wang"))
    {
        return Err(refusal("E_TYPED_TASK_EXECUTOR",
            "typed deadline fixture requires an explicit Win64 MSVC self-link source file"));
    }
    let project = Project::discover(path).map_err(|err| vec![Diagnostic::error_plain(err)])?;
    if !project.manifest.dependencies.is_empty() || project.manifest.build.is_some()
        || !project.manifest.modules.is_default()
    {
        return Err(refusal("E_TYPED_TASK_EXECUTOR",
            "typed deadline fixture cannot use dependencies, build hooks or module overrides"));
    }
    let loaded = loader::load_local(&project, None)?;
    if !matches!(loaded.modules.as_slice(), [module]
        if !module.ast.items.iter().any(|item| matches!(item, Item::Import(_))))
    {
        return Err(refusal("E_TYPED_TASK_EXECUTOR",
            "typed deadline fixture requires one import-free source"));
    }
    let build = check_loaded_with_executor(
        &project, None, loaded, ExecutorProfile::FreestandingWin64DeadlineFixture,
    )?;
    let program = &build.program;
    let proof = program.main_key().and_then(|key| program.functions.get(&key))
        .and_then(|main| main.body.as_ref())
        .and_then(|body| body.stmts.iter().find_map(|stmt| {
            let Stmt::Let { init, mutable: false, .. } = stmt else { return None };
            program.typed_task_launch(init)?.deadline_proof(program)
        }))
        .filter(|_| program.globals.is_empty())
        .ok_or_else(|| refusal("E_TYPED_TASK_LEAF",
            "typed deadline fixture requires the exact checked continuation"))?;
    Ok(FreestandingWin64DeadlineFixture { build, proof })
}

fn refusal(code: &str, message: &str) -> Vec<Diagnostic> {
    vec![Diagnostic::error_code(None, Span::default(), code, message)]
}
