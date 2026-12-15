//! Local routing and frontend check only; never runs a build or lifecycle.
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::{Component, Path};

use wang_core::driver::SourceWatchSession;

#[derive(Serialize)]
struct Document {
    format: &'static str,
    ok: bool,
    plan: Option<Plan>,
    diagnostics: Vec<Issue>,
}

#[derive(Serialize)]
struct Plan {
    target: &'static str,
    mode: String,
    profile: Option<String>,
    plugin_host_requested: Option<bool>,
    out: String,
    members: Vec<Member>,
}

#[derive(Serialize)]
struct Member {
    path: String,
    package: String,
    output_dir: String,
    allowed_modules: Option<BTreeSet<String>>,
    denied_modules: BTreeSet<String>,
    hooks: Hooks,
}

#[derive(Serialize)]
struct Hooks {
    before: bool,
    after: bool,
    on_fail: bool,
}

#[derive(Serialize)]
struct Issue {
    code: &'static str,
    member: Option<String>,
    source_codes: BTreeSet<String>,
}

impl Issue {
    fn new(code: &'static str) -> Self {
        Self { code, member: None, source_codes: BTreeSet::new() }
    }

    fn member(self, path: &str) -> Self {
        Self { member: Some(path.to_owned()), ..self }
    }
}

fn output_leaf(path: &Path) -> Option<&str> {
    let Component::Normal(leaf) = path.components().next()? else { return None };
    let leaf = leaf.to_str()?;
    // Do not accept paths that the host could reinterpret or resolve outside
    // the caller's workspace. The production router checks existing dirs.
    if path.as_os_str() != std::ffi::OsStr::new(leaf) || !leaf.as_bytes().first()?.is_ascii_alphanumeric()
        || !leaf.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        || leaf.len() > 64
    {
        return None;
    }
    let upper = leaf.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (bytes.len() == 4 && bytes[3].is_ascii_digit()
            && (bytes.starts_with(b"COM") || bytes.starts_with(b"LPT")))
    {
        return None;
    }
    Some(leaf)
}

fn token(text: &str) -> bool {
    !text.is_empty() && !text.contains([':', '/', '\\']) && !text.chars().any(char::is_control)
}

fn relative(root: &Path, entry: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for part in entry.strip_prefix(root).ok()?.components() {
        let Component::Normal(name) = part else { return None };
        let name = name.to_str()?;
        if !token(name) { return None; }
        parts.push(name);
    }
    Some(if parts.is_empty() { ".".into() } else { parts.join("/") })
}

fn check(
    path: &Path,
    target: &str,
    out: Option<&Path>,
    mode: &str,
    plugins: bool,
    all: bool,
    profile: Option<&str>,
) -> Result<Plan, Issue> {
    let mode = mode.to_ascii_lowercase();
    if !all || target != "native" || !matches!(mode.as_str(), "server" | "app" | "lib")
        || profile.is_some_and(|name| !token(name))
    {
        return Err(Issue::new("E_BUILD_PLAN_ARGS"));
    }
    let leaf = out.and_then(output_leaf).ok_or_else(|| Issue::new("E_BUILD_PLAN_ARGS"))?;
    let root = std::env::current_dir().and_then(|cwd| cwd.canonicalize())
        .map_err(|_| Issue::new("E_BUILD_PLAN_WORKSPACE"))?;
    let selected = path.canonicalize().map_err(|_| Issue::new("E_BUILD_PLAN_WORKSPACE"))?;
    if selected != root {
        return Err(Issue::new("E_BUILD_PLAN_WORKSPACE"));
    }
    let marker = std::fs::symlink_metadata(root.join(wang_core::project::PROJECT_FILE))
        .map_err(|_| Issue::new("E_BUILD_PLAN_WORKSPACE"))?;
    if !marker.is_file() || marker.file_type().is_symlink() {
        return Err(Issue::new("E_BUILD_PLAN_WORKSPACE"));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if marker.file_attributes() & 0x400 != 0 {
            return Err(Issue::new("E_BUILD_PLAN_WORKSPACE"));
        }
    }
    let workspace = super::requested_workspace(&root, all)
        .map_err(|_| Issue::new("E_BUILD_PLAN_WORKSPACE"))?
        .filter(|workspace| workspace.root == root && workspace.members.len() >= 2)
        .ok_or_else(|| Issue::new("E_BUILD_PLAN_WORKSPACE"))?;
    let out = root.join(leaf);
    // This is the actual build router and its directory/collision preflight.
    // The query never enters the caller's production dispatch or creates a dir.
    let outputs = super::workspace_output::plan(&workspace, Some(&out), target, &mode)
        .map_err(|_| Issue::new("E_BUILD_PLAN_ROUTE"))?;
    let mut members = Vec::with_capacity(workspace.members.len());
    for member in &workspace.members {
        let location = member.root.canonicalize()
            .ok().and_then(|canonical| relative(&root, &canonical))
            .ok_or_else(|| Issue::new("E_BUILD_PLAN_ROUTE"))?;
        let output_dir = outputs.get(&member.root).and_then(|dir| relative(&root, dir))
            .ok_or_else(|| Issue::new("E_BUILD_PLAN_ROUTE"))?;
        member.validate_profile(profile)
            .map_err(|_| Issue::new("E_BUILD_PLAN_PROFILE").member(&location))?;
        // Local mode rejects imported nonlocal dependencies before resolution.
        // Check the very Project discovered by workspace selection.
        let build = SourceWatchSession::local_only().build_project(member, profile)
            .map_err(|errors| {
                let mut issue = Issue::new("E_BUILD_PLAN_CHECK").member(&location);
                issue.source_codes = errors.into_iter().filter_map(|diagnostic| diagnostic.code)
                    .filter(|code| code.len() <= 64 && code.starts_with("E_")
                        && code.bytes().all(|byte| byte.is_ascii_uppercase()
                            || byte.is_ascii_digit() || byte == b'_'))
                    .collect();
                issue
            })?;
        if !token(&build.name)
            || build.allowed_modules.iter().flatten().chain(build.pruned_modules.iter())
                .any(|name| !token(name))
        {
            return Err(Issue::new("E_BUILD_PLAN_METADATA").member(&location));
        }
        let hooks = member.manifest.build.as_ref();
        members.push(Member {
            path: location,
            package: build.name,
            output_dir,
            allowed_modules: build.allowed_modules,
            denied_modules: build.pruned_modules,
            hooks: Hooks {
                before: hooks.is_some_and(|hooks| hooks.before.is_some()),
                after: hooks.is_some_and(|hooks| hooks.after.is_some()),
                on_fail: hooks.is_some_and(|hooks| hooks.on_fail.is_some()),
            },
        });
    }
    members.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(Plan { target: "native", plugin_host_requested: (mode != "lib").then_some(plugins),
        mode, profile: profile.map(str::to_owned), out: leaf.to_owned(), members })
}

pub(crate) fn run(
    path: &Path,
    target: &str,
    out: Option<&Path>,
    mode: &str,
    plugins: bool,
    all: bool,
    profile: Option<&str>,
) -> i32 {
    let (ok, plan, diagnostics) = match check(path, target, out, mode, plugins, all, profile) {
        Ok(plan) => (true, Some(plan), vec![]),
        Err(issue) => (false, None, vec![issue]),
    };
    let doc = Document { format: "wang-build-plan/1", ok, plan, diagnostics };
    println!("{}", serde_json::to_string(&doc).expect("build plan is serializable"));
    if ok { 0 } else { 1 }
}
