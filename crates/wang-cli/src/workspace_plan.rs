//! Render a versioned declared-member plan; never dispatch a build.
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use wang_core::project::local_plan::{self, Affected, Issue, Plan};

#[derive(Serialize)]
struct Document {
    format: &'static str,
    ok: bool,
    plan: Option<Plan>,
    diagnostics: Vec<Issue>,
}

fn document(path: &Path, profile: Option<&str>) -> Document {
    let (plan, diagnostics) = match local_plan::plan(path, profile) {
        Ok(plan) => (Some(plan), Vec::new()),
        Err(error) => (None, vec![error]),
    };
    Document { format: "wang-workspace-plan/1", ok: plan.is_some(), plan, diagnostics }
}

#[derive(Serialize)]
struct AffectedDocument {
    format: &'static str,
    ok: bool,
    plan: Option<Affected>,
    diagnostics: Vec<Issue>,
}

fn affected_document(path: &Path, profile: Option<&str>, changed: &[PathBuf]) -> AffectedDocument {
    let (plan, diagnostics) = match local_plan::affected(path, profile, changed) {
        Ok(plan) => (Some(plan), Vec::new()),
        Err(issue) => (None, vec![issue]),
    };
    AffectedDocument { format: "wang-workspace-affected/1", ok: plan.is_some(), plan, diagnostics }
}

pub fn run(path: &Path, profile: Option<&str>, changed: &[PathBuf]) -> i32 {
    if changed.is_empty() {
        let ordinary = document(path, profile);
        return write_document(&ordinary, ordinary.ok);
    }
    let affected = affected_document(path, profile, changed);
    write_document(&affected, affected.ok)
}

fn write_document(document: &impl Serialize, ok: bool) -> i32 {
    let out = serde_json::to_vec_pretty(document)
        .map_err(io::Error::other)
        .and_then(|mut bytes| {
            bytes.push(b'\n');
            io::stdout().lock().write_all(&bytes)
        });
    match out {
        Ok(()) if ok => 0,
        Ok(()) => 1,
        Err(error) => {
            eprintln!("cannot write workspace plan: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use std::fs;
    use std::path::PathBuf;
    use wang_core::project::LocalWorkspaceRoot;

    struct Fixture {
        root: PathBuf,
        files: Vec<PathBuf>,
        dirs: Vec<PathBuf>,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = std::env::var_os("WANG_TEST_WORKSPACE_PLAN_DIR")
                .expect("workspace plan uses a provisioned runner scratch directory");
            let dir = LocalWorkspaceRoot::open(Path::new(&dir)).unwrap();
            let root = dir.admit_direct_child(Path::new("workspace-plan-fixture")).unwrap();
            fs::create_dir(&root).unwrap();
            Self { root, files: Vec::new(), dirs: Vec::new() }
        }

        fn dir(&mut self, name: &str) {
            let path = self.root.join(name);
            fs::create_dir(&path).unwrap();
            self.dirs.push(path);
        }

        fn file(&mut self, name: &str, text: &str) {
            let path = self.root.join(name);
            let mut file = fs::File::create_new(&path).unwrap();
            self.files.push(path);
            file.write_all(text.as_bytes()).unwrap();
        }

        fn replace(&self, name: &str, text: &str) {
            let path = self.root.join(name);
            assert!(self.files.contains(&path));
            fs::write(path, text).unwrap();
        }

        fn expect_error(&self, profile: Option<&str>, code: &str, member: Option<&str>, dependency: Option<&str>) -> Issue {
            let doc = self.request(profile);
            assert!(!doc.ok && doc.plan.is_none() && doc.diagnostics.len() == 1);
            let issue = doc.diagnostics.into_iter().next().unwrap();
            assert_eq!((issue.code, issue.member.as_deref(), issue.dependency.as_deref()), (code, member, dependency));
            issue
        }

        fn request(&self, profile: Option<&str>) -> Document {
            let mut args = vec!["wang".into(), "workspace-plan".into(), self.root.clone().into_os_string()];
            if let Some(profile) = profile {
                args.extend(["--profile".into(), std::ffi::OsString::from(profile)]);
            }
            let parsed = crate::Cli::try_parse_from(args).unwrap();
            match parsed.command {
                crate::Command::WorkspacePlan { path, profile, changed } if changed.is_empty() =>
                    document(&path, profile.as_deref()),
                _ => panic!("workspace-plan must have its own CLI command"),
            }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            for path in self.files.iter().rev() { let _ = fs::remove_file(path); }
            for path in self.dirs.iter().rev() { let _ = fs::remove_dir(path); }
            let _ = fs::remove_dir(&self.root);
        }
    }

    const MARKER: &str = "[workspace]\nrecursive=false\nmembers=['lib/right','.','lib/common','lib/left']\n";
    const ROOT: &str = "[package]\nname='app'\n[dependencies]\nright={path='lib/right'}\nleft={path='lib/left'}\n[modules]\nallow=['core','gpu']\ndeny=['gpu']\n[modules.profiles.dev]\nallow=['core','ui','gpu','net']\ndeny=['net']\n[build]\nbefore='must-not-read.wang'\n";
    const LEFT: &str = "[package]\nname='internal'\n[dependencies]\none={path='../common'}\ntwo={path='../common'}\n[modules.profiles.dev]\nallow=['core']\n";
    const RIGHT: &str = "[package]\nname='internal'\n[dependencies]\ncommon={path='../common'}\n[modules.profiles.dev]\nallow=['db']\n";
    const COMMON: &str = "[package]\nname='common'\n[modules.profiles.dev]\nallow=['core']\n";

    #[test]
    #[ignore = "writes only tiny owned TOMLs under WANG_TEST_WORKSPACE_PLAN_DIR"]
    fn declared_workspace_plan_reports_ready_batches_without_loading_or_writing_projects() {
        let mut fixture = Fixture::new();
        for dir in ["lib", "lib/left", "lib/right", "lib/common", "lib/undeclared"] {
            fixture.dir(dir);
        }
        fixture.file("wang.project.toml", MARKER);
        fixture.file("wang.toml", ROOT);
        fixture.file("lib/left/wang.toml", LEFT);
        fixture.file("lib/right/wang.toml", RIGHT);
        fixture.file("lib/common/wang.toml", COMMON);
        fixture.file("lib/undeclared/wang.toml", "[poison]]");
        // No entry source or hook exists. Declared planning never reads either.
        let doc = fixture.request(Some("dev"));
        assert!(doc.ok && doc.diagnostics.is_empty());
        assert_eq!(doc.format, "wang-workspace-plan/1");
        assert_eq!(serde_json::to_vec(&doc).unwrap(), serde_json::to_vec(&fixture.request(Some("dev"))).unwrap());
        let plan = doc.plan.unwrap();
        use serde_json::json;
        assert_eq!(json!(plan.ready_batches), json!([["lib/common"], ["lib/left","lib/right"], ["."]]));
        assert_eq!(json!(plan.members.iter().map(|member| &member.path).collect::<Vec<_>>()),
            json!([".","lib/common","lib/left","lib/right"]));
        assert_eq!(plan.members[2].package, plan.members[3].package);
        assert_eq!(json!(plan.members[2].dependencies), json!({"one":"lib/common","two":"lib/common"}));
        assert_eq!(json!(plan.members[0].allowed_modules), json!(["core","ui"]));
        assert_eq!(json!(plan.members[0].denied_modules), json!(["gpu","net"]));
        assert_eq!(json!(plan.members[3].allowed_modules), json!(["db"]));
        assert!(!fixture.root.join("wang.lock").exists() && !fixture.root.join("build").exists());

        fixture.expect_error(Some("absent"), "E_WORKSPACE_PLAN_PROFILE", Some("."), None);
        for (selector, code) in [
            ("{path='../undeclared'}", "E_WORKSPACE_PLAN_TARGET"),
            ("{path='../../..'}", "E_WORKSPACE_PLAN_TARGET"),
            ("{path='C:/elsewhere'}", "E_WORKSPACE_PLAN_SELECTOR"),
            ("{path='../common/../left'}", "E_WORKSPACE_PLAN_SELECTOR"),
            ("{git='https://invalid.example/internal'}", "E_WORKSPACE_PLAN_SELECTOR"),
            ("{path='../common',git='https://invalid.example/internal'}", "E_WORKSPACE_PLAN_SELECTOR"),
            ("{path='../common',version='^1'}", "E_WORKSPACE_PLAN_SELECTOR"),
        ] {
            fixture.replace("lib/left/wang.toml", &format!("[package]\nname='internal'\n[dependencies]\nprobe={selector}\n"));
            fixture.expect_error(None, code, Some("lib/left"), Some("probe"));
        }
        fixture.replace("lib/left/wang.toml", LEFT);
        fixture.replace("lib/common/wang.toml", "[package]\nname='common'\n[dependencies]\nloopback={path='../left'}\n");
        let issue = fixture.expect_error(None, "E_WORKSPACE_PLAN_CYCLE", None, None);
        assert_eq!(json!(issue.cycle), json!([
            {"from":"lib/left","dependency":"one","to":"lib/common"},
            {"from":"lib/common","dependency":"loopback","to":"lib/left"}
        ]));
        fixture.replace("lib/common/wang.toml", "[package]\nname='common'\n[dependencies]\nme={path='.'}\n");
        let issue = fixture.expect_error(None, "E_WORKSPACE_PLAN_CYCLE", None, None);
        assert_eq!(json!(issue.cycle), json!([{"from":"lib/common","dependency":"me","to":"lib/common"}]));
        fixture.replace("lib/common/wang.toml", COMMON);

        fixture.replace("wang.project.toml", "[workspace]\nmembers=['.']\n");
        fixture.expect_error(None, "E_WORKSPACE_PLAN_DECLARATION", None, None);
        fixture.replace("wang.project.toml", "[workspace]\nrecursive=false\nmembers=['lib/*']\n");
        fixture.expect_error(None, "E_WORKSPACE_PLAN_MEMBER", Some("lib/*"), None);
        fixture.replace("wang.project.toml", "[workspace]\nrecursive=false\nmembers=['.','.']\n");
        fixture.expect_error(None, "E_WORKSPACE_PLAN_DUPLICATE", Some("."), None);

        #[cfg(unix)]
        {
            let alias = fixture.root.join("lib/alias");
            std::os::unix::fs::symlink("common", &alias).unwrap();
            fixture.files.push(alias);
            fixture.replace("wang.project.toml", "[workspace]\nrecursive=false\nmembers=['lib/alias']\n");
            fixture.expect_error(None, "E_WORKSPACE_PLAN_MEMBER", Some("lib/alias"), None);
        }
    }
}
