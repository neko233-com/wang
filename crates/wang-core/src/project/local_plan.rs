//! A manifest-only plan for explicitly declared, trusted local workspace members.
//! This is not a source loader, lock resolver, scheduler, or filesystem sandbox.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use super::{ordinary_metadata, LocalWorkspaceRoot, WorkspaceFile, PROJECT_FILE};
use crate::manifest::{Manifest, Project};

mod affected;
mod member_tests;
pub(crate) use member_tests::ExplicitMembers;
pub use affected::{affected, Affected};

const MAX_MEMBERS: usize = 256;
const MAX_EDGES: usize = 4096;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_PATH_BYTES: usize = 2048;
const MAX_PATH_DEPTH: usize = 64;

#[derive(Debug, Serialize)]
pub struct Plan {
    pub profile: Option<String>,
    pub members: Vec<Member>,
    /// All prerequisites of a member appear in strictly earlier batches.
    pub ready_batches: Vec<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct Member {
    pub path: String,
    pub package: String,
    pub allowed_modules: Option<BTreeSet<String>>,
    pub denied_modules: BTreeSet<String>,
    /// Left-hand dependency key -> canonical workspace-relative member path.
    pub dependencies: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub struct Edge {
    pub from: String,
    pub dependency: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub member: Option<String>,
    pub dependency: Option<String>,
    pub message: &'static str,
    pub cycle: Vec<Edge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_version: Option<LocalVersionIssue>,
}

#[derive(Debug, Serialize)]
pub struct LocalVersionIssue {
    pub target: String,
    pub requirement: String,
    pub actual: Option<String>,
}

impl Issue {
    fn new(code: &'static str, message: &'static str) -> Self {
        Self { code, member: None, dependency: None, message, cycle: Vec::new(), local_version: None }
    }

    fn member(mut self, member: &str) -> Self {
        self.member = Some(member.to_owned());
        self
    }

    fn dependency(mut self, dependency: &str) -> Self {
        self.dependency = Some(dependency.to_owned());
        self
    }
}

/// Read only the exact root marker and each admitted direct package manifest.
/// The caller must own the local inputs and not redirect or mutate them during reads.
pub fn plan(path: &Path, profile: Option<&str>) -> Result<Plan, Issue> {
    plan_inner(path, profile).map(|(_, plan, _)| plan)
}

fn plan_inner(path: &Path, profile: Option<&str>) -> Result<(LocalWorkspaceRoot, Plan, bool), Issue> {
    plan_observed(path, profile, |_, _, _| {})
}

fn plan_observed(
    path: &Path, profile: Option<&str>, observe: impl FnMut(&Path, &str, Option<&Manifest>),
) -> Result<(LocalWorkspaceRoot, Plan, bool), Issue> {
    plan_observed_with(path, profile, read_manifest, observe)
}

fn plan_observed_with(
    path: &Path, profile: Option<&str>,
    mut read: impl FnMut(&LocalWorkspaceRoot, &Path) -> Result<String, ()>,
    mut observe: impl FnMut(&Path, &str, Option<&Manifest>),
) -> Result<(LocalWorkspaceRoot, Plan, bool), Issue> {
    let bad_root = || Issue::new("E_WORKSPACE_PLAN_ROOT", "expected an explicit ordinary local workspace directory");
    let bad_workspace = || Issue::new("E_WORKSPACE_PLAN_DECLARATION",
        "expected [workspace] recursive = false and 1–256 literal members in wang.project.toml");
    let root = LocalWorkspaceRoot::open(path).map_err(|_| bad_root())?;
    let text = read(&root, &root.path().join(PROJECT_FILE)).map_err(|_| bad_workspace())?;
    let marker: WorkspaceFile = toml::from_str(&text).map_err(|_| bad_workspace())?;
    if marker.workspace.recursive || marker.workspace.members.is_empty()
        || marker.workspace.members.len() > MAX_MEMBERS
    {
        return Err(bad_workspace());
    }

    observe(&root.path().join(PROJECT_FILE), &text, None);

    // Resolve all member roots first, in lexical declaration order, without
    // enumerating any directories or treating package display names as IDs.
    let mut declarations = marker.workspace.members;
    declarations.sort_unstable();
    let mut admitted = BTreeMap::new();
    for member in declarations {
        let bad_member = || Issue::new("E_WORKSPACE_PLAN_MEMBER",
            "member must name an existing canonical ordinary directory under the selected workspace")
            .member(&member);
        if !relative_path(&member, true) {
            return Err(bad_member());
        }
        let directory = canonical_dir(&root, &root.path().join(&member)).ok_or_else(bad_member)?;
        if relative_id(&root, &directory).as_deref() != Some(member.as_str()) {
            return Err(bad_member());
        }
        if admitted.insert(member.clone(), directory).is_some() {
            return Err(Issue::new("E_WORKSPACE_PLAN_DUPLICATE", "duplicate workspace member").member(&member));
        }
    }
    let by_directory: BTreeMap<_, _> = admitted.iter()
        .map(|(path, directory)| (directory.clone(), path.clone())).collect();
    let mut members = Vec::with_capacity(admitted.len());
    let mut edges = 0;
    let mut has_hooks = false;
    let mut local_versions = BTreeMap::new();
    let mut versioned_edges = Vec::new();
    for (member, directory) in &admitted {
        let bad_manifest = || Issue::new("E_WORKSPACE_PLAN_MANIFEST",
            "expected a readable direct wang.toml of at most 65536 bytes").member(member);
        let text = read(&root, &directory.join("wang.toml")).map_err(|_| bad_manifest())?;
        let raw: toml::Value = toml::from_str(&text).map_err(|_| bad_manifest())?;
        if let Some(version) = raw.get("package").and_then(|package| package.get("version"))
            .and_then(toml::Value::as_str)
        {
            local_versions.insert(member.clone(), version.to_owned());
        }
        let mut dependencies = BTreeMap::new();
        if let Some(declared) = raw.get("dependencies") {
            let declared = declared.as_table().ok_or_else(bad_manifest)?;
            edges += declared.len();
            if edges > MAX_EDGES {
                return Err(Issue::new("E_WORKSPACE_PLAN_LIMIT", "workspace has more than 4096 dependency declarations")
                    .member(member));
            }
            // Keep stable dependency-key order even if TOML's map enables preserve_order.
            let ordered: BTreeMap<_, _> = declared.iter().collect();
            for (dependency, selector) in ordered {
                let bad_selector = || Issue::new("E_WORKSPACE_PLAN_SELECTOR",
                    "each dependency must have only one relative path selector").member(member).dependency(dependency);
                // Check the exact selector field set before deserializing the
                // normal Manifest; unknown/future resolver keys must not decay to a path.
                let table = selector.as_table().filter(|table| table.len() == 1)
                    .ok_or_else(bad_selector)?;
                let (path, requirement) = if let Some(local) = table.get("local_package") {
                    let invalid = || Issue::new("E_WORKSPACE_LOCAL_DECLARATION",
                        "expected local_package with a relative path, stable requirement and non-built-in alias")
                        .member(member).dependency(dependency);
                    let local = local.as_table().filter(|local| local.len() == 2).ok_or_else(invalid)?;
                    let path = local.get("path").and_then(toml::Value::as_str).ok_or_else(invalid)?;
                    let req = local.get("require").and_then(toml::Value::as_str).ok_or_else(invalid)?;
                    if !crate::manifest::valid_local_package_name(dependency)
                        || !crate::manifest::portable_release::range_plan::valid_local_requirement(req)
                    {
                        return Err(invalid());
                    }
                    (path, Some(req))
                } else {
                    (table.get("path").and_then(toml::Value::as_str).ok_or_else(bad_selector)?, None)
                };
                if !relative_path(path, false) { return Err(bad_selector()); }
                let bad_target = || Issue::new("E_WORKSPACE_PLAN_TARGET",
                    "dependency must resolve to an ordinary declared member inside this workspace")
                    .member(member).dependency(dependency);
                let target = dependency_dir(&root, directory, path).ok_or_else(bad_target)?;
                let target = by_directory.get(&target).ok_or_else(bad_target)?;
                if let Some(requirement) = requirement {
                    versioned_edges.push((member.clone(), dependency.to_owned(), target.clone(), requirement.to_owned()));
                }
                dependencies.insert(dependency.to_owned(), target.clone());
            }
        }
        let manifest: Manifest = raw.try_into().map_err(|_| bad_manifest())?;
        has_hooks |= manifest.build.is_some();
        let project = Project {
            root: directory.clone(),
            entry: manifest.entry_path(directory),
            manifest,
            single_file: false,
        };
        project.validate_profile(profile).map_err(|_| Issue::new("E_WORKSPACE_PLAN_PROFILE",
            "the selected module profile is not declared by this member").member(member))?;
        observe(&directory.join("wang.toml"), &text, Some(&project.manifest));
        let policy = &project.manifest.modules;
        members.push(Member {
            path: member.clone(),
            package: project.name().to_owned(),
            allowed_modules: (!policy.is_default()).then(|| policy.effective_allow(profile)),
            denied_modules: policy.effective_deny(profile),
            dependencies,
        });
    }

    // Every descriptor comes from the same admitted direct manifest read,
    // including the explicit version. Never substitute Package's default.
    for (member, dependency, target, requirement) in versioned_edges {
        let actual = local_versions.get(&target);
        let matched = actual.and_then(|version|
            crate::manifest::portable_release::range_plan::local_requirement_matches(&requirement, version));
        let mut error = match matched {
            Some(true) => continue,
            Some(false) => Issue::new("E_WORKSPACE_LOCAL_VERSION",
                "declared local member version does not satisfy the requirement"),
            None => Issue::new("E_WORKSPACE_LOCAL_VERSION",
                "versioned local dependency requires an explicit canonical stable target package.version"),
        }.member(&member).dependency(&dependency);
        // Do not echo malformed or arbitrary user strings. Valid parser
        // values are short; missing/invalid values remain unreported.
        error.local_version = Some(LocalVersionIssue {
            target, requirement, actual: actual.filter(|_| matched.is_some()).cloned(),
        });
        return Err(error);
    }
    let ready_batches = batches(&members)?;
    Ok((root, Plan { profile: profile.map(str::to_owned), members, ready_batches }, has_hooks))
}

fn read_manifest(root: &LocalWorkspaceRoot, path: &Path) -> Result<String, ()> {
    let admitted = root.admit_file(path).map_err(|_| ())?;
    if !ordinary_metadata(&admitted).map_err(|_| ())?.is_some_and(|entry| entry.is_file()) {
        return Err(());
    }
    let mut bytes = Vec::new();
    File::open(admitted).map_err(|_| ())?.take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes).map_err(|_| ())?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(());
    }
    String::from_utf8(bytes).map_err(|_| ())
}

fn relative_path(path: &str, member: bool) -> bool {
    if path.len() > MAX_PATH_BYTES || path.contains(['\\', ':', '*', '?'])
        || path.chars().any(char::is_control)
    {
        return false;
    }
    if path == "." {
        return true;
    }
    let mut descending = false;
    for (index, part) in path.split('/').enumerate() {
        if index >= MAX_PATH_DEPTH || part.is_empty() {
            return false;
        }
        match part {
            "." | ".." if member || descending => return false,
            "." | ".." => {}
            _ => descending = true,
        }
    }
    true
}

fn dependency_dir(root: &LocalWorkspaceRoot, member: &Path, path: &str) -> Option<PathBuf> {
    // The validated path only allows dot/parent steps before descending.
    // Do not hand unsplit parent steps to PathBuf::join: Windows verbatim
    // paths can normalize them before LocalWorkspaceRoot sees the walk.
    let mut target = member.to_path_buf();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." if target == root.path() => return None,
            ".." => { if !target.pop() { return None; } }
            name => target.push(name),
        }
    }
    canonical_dir(root, &target)
}

fn canonical_dir(root: &LocalWorkspaceRoot, path: &Path) -> Option<PathBuf> {
    let admitted = root.admit_dir(path).ok()?;
    // Admission precedes canonicalization and checks the final spelling again.
    root.admit_dir(&admitted.canonicalize().ok()?).ok()
}

fn relative_id(root: &LocalWorkspaceRoot, directory: &Path) -> Option<String> {
    let names: Vec<_> = directory.strip_prefix(root.path()).ok()?.components()
        .map(|part| match part { Component::Normal(name) => name.to_str(), _ => None })
        .collect::<Option<_>>()?;
    Some(if names.is_empty() { ".".into() } else { names.join("/") })
}

fn batches(members: &[Member]) -> Result<Vec<Vec<String>>, Issue> {
    let by_path: BTreeMap<_, _> = members.iter().map(|member| (member.path.as_str(), member)).collect();
    let mut remaining = BTreeMap::new();
    let mut outgoing = BTreeMap::<&str, BTreeSet<&str>>::new();
    let mut ready = BTreeSet::new();
    for member in members {
        let from = member.path.as_str();
        let targets: BTreeSet<_> = member.dependencies.values().map(String::as_str).collect();
        remaining.insert(from, targets.len());
        if targets.is_empty() {
            ready.insert(from);
        }
        for target in targets {
            outgoing.entry(target).or_default().insert(from);
        }
    }

    let mut batches = Vec::new();
    while !ready.is_empty() {
        let current = std::mem::take(&mut ready);
        let mut batch = Vec::with_capacity(current.len());
        for path in current {
            batch.push(path.to_owned());
            remaining.remove(path);
            if let Some(dependents) = outgoing.remove(path) {
                for dependent in dependents {
                    let count = remaining.get_mut(dependent).expect("dependent waits for this member");
                    *count -= 1;
                    if *count == 0 {
                        ready.insert(dependent);
                    }
                }
            }
        }
        batches.push(batch);
    }
    let Some((&start, _)) = remaining.first_key_value() else { return Ok(batches); };

    // Each remaining member still has a remaining prerequisite. Follow one
    // deterministic labeled edge per row; omit any noncycle prefix.
    let mut current = start;
    let mut index = BTreeMap::new();
    let mut trace = Vec::new();
    loop {
        if let Some(first) = index.insert(current, trace.len()) {
            let mut issue = Issue::new("E_WORKSPACE_PLAN_CYCLE", "declared workspace dependencies contain a cycle");
            issue.cycle = trace.split_off(first);
            return Err(issue);
        }
        let (label, target) = by_path[current].dependencies.iter()
            .find(|(_, target)| remaining.contains_key(target.as_str()))
            .expect("unprocessed member retains an unprocessed prerequisite");
        trace.push(Edge { from: current.to_owned(), dependency: label.clone(), to: target.clone() });
        current = target.as_str();
    }
}
