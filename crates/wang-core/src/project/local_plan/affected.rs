//! Bounded declared-graph impact selection. Does not open source bodies or
//! tell an agent it is safe to skip tests outside the declared graph.
use super::{Issue, Plan, ordinary_metadata, plan_inner, relative_id, relative_path};
use serde::Serialize;
use std::{collections::{BTreeMap, BTreeSet, VecDeque}, path::{Path, PathBuf}};

const MAX_CHANGES: usize = 256;

#[derive(Debug, Serialize)]
pub struct Affected {
    pub coverage: &'static str,
    pub may_skip_unlisted: bool,
    pub selection: &'static str,
    pub full_reasons: BTreeSet<&'static str>,
    pub changed: Vec<String>,
    pub ready_batches: Vec<Vec<String>>,
    pub test_owner_labels: Vec<String>,
    pub profile: Option<String>,
}

pub(super) fn input_path(text: &str) -> bool {
    text != "." && relative_path(text, true) && text.split('/').all(|part|
        !part.ends_with([' ', '.']) && part.bytes().all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b)))
        && !text.split('/').any(|part| part.eq_ignore_ascii_case(".git"))
}

fn bad_input() -> Issue {
    Issue::new("E_WORKSPACE_AFFECTED_PATH",
        "each changed path must name a current ordinary workspace file using its exact relative spelling")
}

pub(super) fn changed_paths(changed: &[PathBuf]) -> Result<BTreeSet<&str>, Issue> {
    if changed.is_empty() || changed.len() > MAX_CHANGES { return Err(bad_input()); }
    let mut exact = BTreeSet::new();
    let mut folded = BTreeMap::new();
    for input in changed {
        let text = input.to_str().filter(|path| input_path(path)).ok_or_else(bad_input)?;
        if folded.insert(text.to_ascii_lowercase(), text).is_some_and(|prior| prior != text) {
            return Err(bad_input());
        }
        exact.insert(text);
    }
    Ok(exact)
}

pub fn affected(path: &Path, profile: Option<&str>, changed: &[PathBuf]) -> Result<Affected, Issue> {
    let exact = changed_paths(changed)?;
    let (root, plan, has_hooks) = plan_inner(path, profile).map_err(redact_issue)?;
    affected_observed(&root, &plan, has_hooks, exact, None)
}

type SourceFileProof<'a> = dyn Fn(&Path, &Path) -> std::io::Result<()> + 'a;

pub(super) fn affected_observed(
    root: &super::LocalWorkspaceRoot, plan: &Plan, has_hooks: bool, exact: BTreeSet<&str>,
    held_source: Option<&SourceFileProof<'_>>,
) -> Result<Affected, Issue> {
    let mut members = BTreeMap::<PathBuf, &str>::new();
    let mut folded_members = BTreeSet::new();
    for member in &plan.members {
        if (member.path != "." && !input_path(&member.path))
            || !folded_members.insert(member.path.to_ascii_lowercase())
        {
            return Err(Issue::new("E_WORKSPACE_AFFECTED_OWNER", "ambiguous or unsupported declared workspace owner"));
        }
        let member_path = if member.path == "." { root.path().to_owned() } else { root.path().join(&member.path) };
        members.insert(member_path, member.path.as_str());
    }

    let mut seeds = BTreeSet::new();
    let mut full_reasons = BTreeSet::new();
    if has_hooks { full_reasons.insert("lifecycle-hooks-declared"); }
    for &relative in &exact {
        let requested = root.path().join(relative);
        let file = root.admit_file(&requested).map_err(|_| bad_input())?;
        if !ordinary_metadata(&file).map_err(|_| bad_input())?.is_some_and(|entry| entry.is_file()) {
            return Err(bad_input());
        }
        let source_proof = held_source.filter(|_| file.extension().and_then(|ext| ext.to_str()) == Some("wang"));
        // Only the held affected check may defer this exact spelling proof;
        // its observed owner is determined before opening the source handle.
        // Config changes and the advisory planner keep their existing path.
        let actual = if source_proof.is_some() { file } else {
            file.canonicalize().map_err(|_| bad_input())?
        };
        if relative_id(root, &actual).as_deref() != Some(relative) { return Err(bad_input()); }

        if relative == "wang.project.toml" {
            full_reasons.insert("workspace-declaration-changed");
            continue;
        }
        let bad_owner = || Issue::new("E_WORKSPACE_AFFECTED_OWNER", "changed path does not belong to an unambiguous declared member");
        let (owner, label) = actual.ancestors().skip(1)
            .find_map(|parent| members.get_key_value(parent)).ok_or_else(bad_owner)?;
        // Never absorb an undeclared nested package or separate workspace
        // into a parent member. Inspect only exact ordinary marker metadata.
        for parent in actual.ancestors().skip(1).take_while(|parent| *parent != owner.as_path()) {
            for marker in ["wang.toml", "wang.project.toml"] {
                let candidate = root.admit_file(&parent.join(marker)).map_err(|_| bad_owner())?;
                if ordinary_metadata(&candidate).map_err(|_| bad_owner())?.is_some() {
                    return Err(bad_owner());
                }
            }
        }
        let leaf = actual.file_name().and_then(|leaf| leaf.to_str()).ok_or_else(bad_input)?;
        if matches!(leaf, "wang.toml" | "wang.project.toml" | "wang.lock" | "wang.tasks.toml") {
            if actual.parent() != Some(owner.as_path()) { return Err(bad_owner()); }
            full_reasons.insert("member-configuration-changed");
        } else if actual.extension().and_then(|ext| ext.to_str()) == Some("wang") {
            if let Some(prove) = source_proof { prove(owner, &actual).map_err(|_| bad_input())?; }
            seeds.insert(*label);
        } else {
            return Err(Issue::new("E_WORKSPACE_AFFECTED_KIND", "unknown change kind; request a full workspace check instead"));
        }
    }

    let full = !full_reasons.is_empty();
    let chosen = if full {
        plan.members.iter().map(|member| member.path.as_str()).collect()
    } else {
        reverse_closure(plan, seeds)
    };
    let ready_batches = plan.ready_batches.iter().map(|batch| batch.iter()
        .filter(|path| chosen.contains(path.as_str())).cloned().collect::<Vec<_>>())
        .filter(|batch| !batch.is_empty()).collect::<Vec<_>>();
    let test_owner_labels = ready_batches.iter().flatten().cloned().collect();
    Ok(Affected {
        coverage: "declared-package-edges", may_skip_unlisted: false,
        selection: if full { "full" } else { "affected" },
        full_reasons, changed: exact.into_iter().map(str::to_owned).collect(), ready_batches, test_owner_labels,
        profile: plan.profile.clone(),
    })
}

fn redact_issue(mut issue: Issue) -> Issue {
    fn label(text: &str) -> bool {
        !text.is_empty() && text.len() <= 128
            && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-. ".contains(&byte))
    }
    if issue.member.as_deref().is_some_and(|path| path != "." && !input_path(path)) {
        issue.member = None;
    }
    if issue.dependency.as_deref().is_some_and(|name| !label(name)) { issue.dependency = None; }
    if issue.local_version.as_ref().is_some_and(|detail| detail.target != "." && !input_path(&detail.target)) {
        issue.local_version = None;
    }
    if issue.cycle.iter().any(|edge| (edge.from != "." && !input_path(&edge.from))
        || (edge.to != "." && !input_path(&edge.to)) || !label(&edge.dependency))
    {
        issue.cycle.clear();
    }
    issue
}

fn reverse_closure<'a>(plan: &'a Plan, mut chosen: BTreeSet<&'a str>) -> BTreeSet<&'a str> {
    let mut reverse = BTreeMap::<&str, BTreeSet<&str>>::new();
    for member in &plan.members {
        for target in member.dependencies.values() {
            reverse.entry(target.as_str()).or_default().insert(member.path.as_str());
        }
    }
    let mut todo = chosen.iter().copied().collect::<VecDeque<_>>();
    while let Some(member) = todo.pop_front() {
        if let Some(dependents) = reverse.get(member) {
            for &dependent in dependents {
                if chosen.insert(dependent) { todo.push_back(dependent); }
            }
        }
    }
    chosen
}
