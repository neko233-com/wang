//! Filesystem and checker admission only. No CLI path consumes this packet
//! until the independently qualified native production role is promoted.
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};

use super::{check_loaded_with_executor, Build};
use crate::ast::{ExprId, ExprKind, Item, Stmt, UnOp};
use crate::checker::{ExecutorProfile, Res};
use crate::ir::{Call, CallTarget, CheckedTypedDeadline, TypedTaskKind};
use crate::manifest::Project;
use crate::source::Diagnostic;
use crate::{loader, Span};

/// Owns immutable same-build proof. This is not a VM grant, an object-cache
/// input, or a general Build source. The final native consumer must verify
/// its independent Console/no-plugin target, asset and publication contracts.
#[doc(hidden)]
pub struct Win64StockDeadlineSource {
    build: Build,
    proof: CheckedTypedDeadline,
    capture: i32,
}

/// A read-only certificate view. It cannot authorize another checked graph.
#[doc(hidden)]
pub struct Win64StockDeadlineSites<'a> {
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

impl Win64StockDeadlineSource {
    pub fn build(&self) -> &Build { &self.build }

    /// Exact IDs are meaningful only against this immutable Build.
    pub fn checked(&self) -> (&Build, Win64StockDeadlineSites<'_>, i32) {
        let p = &self.proof;
        (&self.build, Win64StockDeadlineSites {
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
        }, self.capture)
    }
}

fn refuse(code: &'static str, message: &'static str) -> Vec<Diagnostic> {
    vec![Diagnostic::error_code(None, Span::default(), code, message)]
}

fn local_file(path: &Path) -> Result<PathBuf, Vec<Diagnostic>> {
    let denied = || refuse("E_TYPED_TASK_EXECUTOR",
        "native deadline requires a direct local Win64 MSVC source without an external compiler");
    if std::env::var_os("WANG_AOT_CC").is_some()
        || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("wang"))
    {
        return Err(denied());
    }
    let path = std::path::absolute(path).map_err(|_| denied())?;
    if !matches!(path.components().next(), Some(Component::Prefix(p))
        if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        || path.components().any(|p| match p {
            Component::ParentDir | Component::CurDir => true,
            Component::Normal(name) => name.to_string_lossy().contains(':'),
            _ => false,
        })
        || !std::fs::symlink_metadata(&path)
            .is_ok_and(|m| m.is_file() && m.file_attributes() & 0x400 == 0)
    {
        return Err(denied());
    }
    if path.ancestors().skip(1).any(|p| !std::fs::symlink_metadata(p)
        .is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0))
    {
        return Err(denied());
    }
    Ok(path)
}

/// Exact direct source opening with no supplied or synthetic Project bypass.
/// Ineligible roles have no access to this checker. Callers must not retry
/// an admitted-but-failed deadline on a legacy AOT/VM/hosted backend.
#[doc(hidden)]
pub fn build_win64_stock_deadline_source(
    path: &Path, profile: Option<&str>,
) -> Result<Win64StockDeadlineSource, Vec<Diagnostic>> {
    if profile.is_some() {
        return Err(refuse("E_TYPED_TASK_EXECUTOR", "native deadline has no named profile override"));
    }
    let path = local_file(path)?;
    let project = Project::discover(&path).map_err(|err| vec![Diagnostic::error_plain(err)])?;
    if !project.single_file || !project.manifest.dependencies.is_empty() || project.manifest.build.is_some() {
        return Err(refuse("E_TYPED_TASK_EXECUTOR",
            "native deadline requires one explicit source without dependencies or build hooks"));
    }
    let loaded = loader::load_local(&project, None)?;
    if !matches!(loaded.modules.as_slice(), [m]
        if !m.ast.items.iter().any(|item| matches!(item, Item::Import(_))))
    {
        return Err(refuse("E_TYPED_TASK_CONTEXT", "native deadline requires one import-free source"));
    }
    let build = check_loaded_with_executor(&project, None, loaded, ExecutorProfile::FreestandingWin64StockDeadline)?;
    let program = &build.program;
    let Some((proof, capture)) = exact_root(&build) else {
        return Err(refuse("E_TYPED_TASK_CONTEXT",
            "native deadline needs one checked direct literal launch, await and result print"));
    };
    let active = ["Assert", "Io", "Task"];
    if program.referenced_capabilities().any(|name| !active.contains(&name))
        || build.allowed_modules.as_ref().is_some_and(|allow| active.iter().any(|name| !allow.contains(*name)))
        || active.iter().any(|name| build.pruned_modules.contains(*name))
    {
        return Err(refuse("E_MODULE_DENIED", "native deadline exceeds the effective package or native role ceiling"));
    }
    Ok(Win64StockDeadlineSource { build, proof, capture })
}

fn exact_root(build: &Build) -> Option<(CheckedTypedDeadline, i32)> {
    let p = &build.program;
    let main = p.functions.get(&p.main_key()?)?;
    if !p.globals.is_empty() || main.module != p.entry || main.is_async || main.is_extern || main.dll.is_some()
        || !main.params.is_empty() || !main.annotations.is_empty() || !main.type_params.is_empty()
        || main.generic_instance.is_some() || main.ret != crate::Type::Void
    {
        return None;
    }
    let [Stmt::Let { init: launch, mutable: false, .. },
        Stmt::Let { name: result, init: awaited, mutable: false, .. },
        Stmt::Expr(printed)] = main.body.as_ref()?.stmts.as_slice()
    else { return None };
    let launch_site = p.typed_task_launch(launch)?;
    let proof = launch_site.deadline_proof(p)?;
    let wait = p.typed_task_await(awaited)?;
    if proof.owner_entry != main.key || proof.root_await != awaited.id
        || wait.site != proof.root_await || wait.launch != proof.launch
    {
        return None;
    }
    let ExprKind::Call { args, .. } = &launch.kind else { return None };
    let [target, capture] = args.as_slice() else { return None };
    if target.id != proof.target || capture.id != proof.capture
        || p.types.get(capture.id as usize) != Some(&TypedTaskKind::Int32.value_type())
    {
        return None;
    }
    let capture = match &capture.kind {
        ExprKind::Int(n) => i32::try_from(*n).ok()?,
        ExprKind::Unary { op: UnOp::Neg, expr } => {
            let ExprKind::Int(n) = &expr.kind else { return None };
            i32::try_from(n.checked_neg()?).ok()?
        }
        _ => return None,
    };
    let call = Call::lower(printed, p.resolutions.get(printed.id as usize)?)?;
    let (CallTarget::Builtin("Io.Println"), [printed_result]) = (call.target, call.arguments())
        else { return None };
    if !matches!(&printed_result.kind, ExprKind::Ident(name) if name == result)
        || !matches!(p.resolutions.get(printed_result.id as usize), Some(Res::None))
        || p.types.get(printed_result.id as usize) != Some(&TypedTaskKind::Int32.value_type())
    {
        return None;
    }
    Some((proof, capture))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, OpenOptions};
    use std::sync::atomic::{AtomicUsize, Ordering};

    const TEXT: &str = r#"
async fn echo(n: int32) -> int32 {
    let timer: Task = Task.AfterMs(n);
    let ready: bool = await timer.Join();
    Assert(ready);
    return n;
}
fn main() {
    let pending: Task<int32> = Task.Launch(echo, 7);
    let result: int32 = await pending;
    Io.Println(result);
}
"#;
    const MANIFEST: &str = "[package]\nname='deadline'\nversion='0.1.0'\nentry='main.wang'\n";
    struct Case(PathBuf);
    impl Drop for Case {
        fn drop(&mut self) {
            for file in ["main.wang", "wang.toml"] {
                let _ = fs::remove_file(self.0.join(file));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }
    impl Case {
        fn create() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            for _ in 0..32 {
                let d = std::env::temp_dir().join(format!("wang-native-stock-policy-{}-{}",
                    std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
                match fs::create_dir(&d) {
                    Ok(()) => {
                        let root = Self(d);
                        use std::io::Write;
                        OpenOptions::new().write(true).create_new(true).open(root.0.join("main.wang"))
                            .unwrap().write_all(TEXT.as_bytes()).unwrap();
                        return root;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("private source case: {error}"),
                }
            }
            panic!("no empty private source case");
        }

        fn policy(&self, clauses: &str) {
            fs::write(self.0.join("wang.toml"), format!("{MANIFEST}{clauses}")).unwrap();
        }
    }

    fn rejects(result: Result<Win64StockDeadlineSource, Vec<Diagnostic>>, code: &str) {
        let diagnostics = result.err().expect("native deadline check unexpectedly admitted");
        assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some(code)), "{diagnostics:?}");
    }

    #[test]
    fn stock_native_deadline_requires_real_package_policy_and_exact_unaliased_sites() {
        let case = Case::create();
        let source = case.0.join("main.wang");
        case.policy("[modules]\nallow=['Assert','Io','Task']\ndeny=['Net']\n");
        let packet = build_win64_stock_deadline_source(&source, None).unwrap();
        let (build, proof, capture) = packet.checked();
        assert_eq!(capture, 7);
        assert_eq!(proof.owner_entry, "m0::main");
        assert_eq!(proof.worker, "m0::echo");
        assert_ne!(proof.launch, proof.root_await);
        assert_ne!(proof.producer, proof.worker_await);
        assert_eq!(build.allowed_modules.as_ref().unwrap().iter().cloned().collect::<Vec<_>>(),
            ["Assert", "Io", "Task"]);
        assert!(build.pruned_modules.contains("Net"));
        rejects(super::super::native_source::build_freestanding_win64_source(&source, None)
            .map(|_| panic!("ordinary native origin widened")), "E_TYPED_TASK_LEAF");

        rejects(build_win64_stock_deadline_source(&source, Some("default")), "E_TYPED_TASK_EXECUTOR");
        rejects(build_win64_stock_deadline_source(&case.0, None), "E_TYPED_TASK_EXECUTOR");
        case.policy("[modules]\nallow=['Assert','Io']\n");
        rejects(build_win64_stock_deadline_source(&source, None), "E_MODULE_DENIED");
        case.policy("[build]\nbefore='must-never-run.wang'\n");
        rejects(build_win64_stock_deadline_source(&source, None), "E_TYPED_TASK_EXECUTOR");
        case.policy("[dependencies]\nunused={path='never-opened'}\n");
        rejects(build_win64_stock_deadline_source(&source, None), "E_TYPED_TASK_EXECUTOR");
        case.policy("");
        fs::write(&source, TEXT.replace("Io.Println(result);", "Io.Println(7);")).unwrap();
        rejects(build_win64_stock_deadline_source(&source, None), "E_TYPED_TASK_CONTEXT");
        fs::write(&source, format!("let global: int32 = 3;\n{TEXT}")).unwrap();
        assert!(build_win64_stock_deadline_source(&source, None).is_err());
    }
}
