//! Only for explicit, locally owned and quiescent workspaces. No hooks or acquisition.
use super::{canonical_dir, ordinary_metadata, plan_observed_with, read_manifest, relative_id, Issue, Plan, PROJECT_FILE};
use super::affected::input_path;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use super::{Affected, affected::{affected_observed, changed_paths}};
use crate::driver::Build;
use crate::manifest::{Manifest, Project};
use crate::project::LocalWorkspaceRoot;
use crate::testing::{self, SelectedTestFile};
use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}};

const MAX_ENTRIES: usize = 4096;
const MAX_TEST_FILES: usize = 16;
const DECLARATION: &str = "E_WORKSPACE_TEST_DECLARATION: expected a bounded explicit local workspace without lifecycle hooks";
const OWNER: &str = "E_WORKSPACE_TEST_OWNER: expected an exact declared local test or source owner with no nested boundary";
const LIMIT: &str = "E_WORKSPACE_TEST_LIMIT: selected member exceeds the bounded test inventory";
const STALE: &str = "E_WORKSPACE_TEST_STALE: workspace declaration or member manifest changed during preparation";

const CHECK_DECLARATION: &str = "E_WORKSPACE_CHECK_DECLARATION: expected a bounded explicit local workspace without lifecycle hooks";
const CHECK_OWNER: &str = "E_WORKSPACE_CHECK_OWNER: expected an exact declared local source owner with no nested boundary";
const CHECK_STALE: &str = "E_WORKSPACE_CHECK_STALE: workspace declaration or member manifest changed during preparation";
const CHECK_SOURCE_STALE: &str = "E_WORKSPACE_CHECK_STALE: consumed source changed during preparation";
const CHECK_ALIAS: &str = "E_WORKSPACE_CHECK_ALIAS: declared local dependency key matches a built-in package";
const TEST_SOURCE_STALE: &str = "E_WORKSPACE_TEST_STALE: selected files or checked source changed during preparation";

type PlanConfigRead<'a> = dyn Fn(&LocalWorkspaceRoot, &Path) -> Result<String, ()> + 'a;

pub(crate) struct ExplicitMembers {
    pub(crate) root: LocalWorkspaceRoot,
    configs: BTreeMap<PathBuf, String>,
    pub(crate) manifests: BTreeMap<PathBuf, Manifest>,
    pub(crate) edges: BTreeMap<PathBuf, BTreeMap<String, PathBuf>>,
    labels: BTreeMap<String, PathBuf>,
    selected: PathBuf,
    checking_entry: bool,
}

impl ExplicitMembers {
    pub(crate) fn open(path: &Path, id: &str, profile: Option<&str>) -> Result<Self, String> {
        Self::open_admitted(path, id, profile, false)
    }

    pub(crate) fn open_for_check(path: &Path, id: &str) -> Result<Self, String> {
        // The bounded plan reserves graph authority only. Ordinary checking
        // validates the requested profile of the selected application, not
        // the names of profiles in unrelated workspace manifests.
        Self::open_admitted(path, id, None, true)
    }

    fn open_admitted(path: &Path, id: &str, profile: Option<&str>, checking_entry: bool) -> Result<Self, String> {
        Self::open_observed(path, profile, checking_entry, None, |_, _| Ok((id.to_owned(), ())))
            .map(|(members, ())| members)
    }

    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn open_affected(
        path: &Path, changed: &[PathBuf],
        custody: &crate::manifest::portable_release::offline_input::AffectedWorkspaceRoot<'_>,
    ) -> Result<(Self, Affected, Vec<String>), String>
    {
        let issue = |error: Issue| format!("{}: {}", error.code, error.message);
        let exact = changed_paths(changed).map_err(issue)?;
        let read = |root: &LocalWorkspaceRoot, file: &Path|
            read_affected_config(custody, root, file);
        let (members, (impact, unselected)) = Self::open_observed(path, None, true, Some(&read), |root, plan| {
            if custody.path() != root.path() { return Err(CHECK_OWNER.into()); }
            let confirm = |owner: &Path, file: &Path| custody.prove_source_file(owner, file);
            let impact = affected_observed(root, plan, false, exact, Some(&confirm)).map_err(issue)?;
            if impact.changed.iter().any(|path| path.rsplit('/').next()
                .is_some_and(|leaf| matches!(leaf, "wang.lock" | "wang.tasks.toml")))
            {
                return Err("E_WORKSPACE_AFFECTED_CONFIG: lock or task changes require a separate full check".into());
            }
            let first = impact.ready_batches.iter().flatten().next()
                .ok_or("E_WORKSPACE_AFFECTED_PATH: no declared member can be checked")?.clone();
            let unselected = {
                let selected = impact.ready_batches.iter().flatten().map(String::as_str).collect::<BTreeSet<_>>();
                plan.ready_batches.iter().flatten().filter(|member| !selected.contains(member.as_str()))
                    .cloned().collect()
            };
            Ok((first, (impact, unselected)))
        })?;
        Ok((members, impact, unselected))
    }

    fn open_observed<T>(
        path: &Path, profile: Option<&str>, checking_entry: bool,
        read: Option<&PlanConfigRead<'_>>,
        choose: impl FnOnce(&LocalWorkspaceRoot, &Plan) -> Result<(String, T), String>,
    ) -> Result<(Self, T), String> {
        let owner = if checking_entry { CHECK_OWNER } else { OWNER };
        let mut configs = BTreeMap::new();
        let mut manifests = BTreeMap::new();
        let read_plan = |root: &LocalWorkspaceRoot, file: &Path| match read {
            Some(read) => read(root, file),
            None => read_manifest(root, file),
        };
        let (root, plan, has_hooks) = plan_observed_with(path, profile, read_plan, |file, text, manifest| {
            configs.insert(file.to_owned(), text.to_owned());
            if let Some(manifest) = manifest {
                manifests.insert(file.parent().expect("direct member manifest").to_owned(), manifest.clone());
            }
        }).map_err(|issue: Issue| {
            if let Some(detail) = issue.local_version {
                format!("{}: {} (member={}, dependency={}, target={}, require={}, actual={})",
                    issue.code, issue.message, issue.member.as_deref().unwrap_or("?"),
                    issue.dependency.as_deref().unwrap_or("?"), detail.target,
                    detail.requirement, detail.actual.as_deref().unwrap_or("missing or invalid"))
            } else {
                format!("{}: {}", issue.code, issue.message)
            }
        })?;
        if has_hooks {
            return Err((if checking_entry { CHECK_DECLARATION } else { DECLARATION }).into());
        }
        let mut labels = BTreeMap::new();
        let mut folded = BTreeSet::new();
        for member in &plan.members {
            if (member.path != "." && (!input_path(&member.path) ||
                member.path.split('/').any(testing::skipped_dir)))
                || !folded.insert(member.path.to_ascii_lowercase())
            { return Err(owner.into()); }
            let directory = canonical_dir(&root, &root.path().join(&member.path)).ok_or(owner)?;
            if relative_id(&root, &directory).as_deref() != Some(member.path.as_str())
                || !manifests.contains_key(&directory) { return Err(owner.into()); }
            labels.insert(member.path.clone(), directory);
        }
        let (id, selection) = choose(&root, &plan)?;
        let edges: BTreeMap<PathBuf, BTreeMap<String, PathBuf>> = plan.members.iter().map(|member| (
            labels[member.path.as_str()].clone(),
            member.dependencies.iter().map(|(alias, target)|
                (alias.clone(), labels[target.as_str()].clone())).collect(),
        )).collect();
        let mut admitted = Self {
            root, configs, manifests, edges, labels, selected: PathBuf::new(), checking_entry,
        };
        admitted.select_member(&id)?;
        admitted.require_current_config_with(read)?;
        Ok((admitted, selection))
    }

    pub(crate) fn select_member(&mut self, id: &str) -> Result<(), String> {
        let selected = self.labels.get(id).ok_or(if self.checking_entry {
            "E_WORKSPACE_CHECK_MEMBER: unknown canonical workspace member ID"
        } else {
            "E_WORKSPACE_TEST_MEMBER: unknown canonical workspace member ID"
        })?.clone();
        if self.checking_entry {
            // The ordinary loader looks up stock built-in packages before
            // following an edge. A local key in the selected graph may not
            // nominate both. No source or ambient package lookup occurs here.
            let mut pending = vec![selected.as_path()];
            let mut seen = BTreeSet::new();
            while let Some(member) = pending.pop() {
                if !seen.insert(member) { continue; }
                for (alias, target) in self.edges.get(member).ok_or(CHECK_OWNER)? {
                    if crate::builtin_packages::lookup(alias).is_some() { return Err(CHECK_ALIAS.into()); }
                    pending.push(target.as_path());
                }
            }
        }
        self.selected = selected;
        Ok(())
    }

    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn observed_workspace_marker_is(&self, raw: &[u8]) -> bool {
        self.configs.get(&self.root.path().join(PROJECT_FILE))
            .is_some_and(|expected| expected.as_bytes() == raw)
    }

    pub(crate) fn project(&self, path: &Path) -> Project {
        Project {
            root: self.selected.clone(),
            entry: path.to_owned(),
            manifest: self.manifests[&self.selected].clone(),
            single_file: false,
        }
    }

    pub(crate) fn is_entry_check(&self) -> bool { self.checking_entry }

    pub(crate) fn owner_error(&self) -> &'static str {
        if self.checking_entry { CHECK_OWNER } else { OWNER }
    }

    pub(crate) fn read_limit_error(&self) -> &'static str {
        if self.checking_entry {
            "E_WORKSPACE_CHECK_LIMIT: cannot read bounded UTF-8 member source"
        } else {
            "E_WORKSPACE_TEST_LIMIT: cannot read bounded UTF-8 test source"
        }
    }

    pub(crate) fn entry_project(&self) -> Result<Project, &'static str> {
        let entry = self.declared_entry(&self.selected, &self.manifests[&self.selected])?;
        Ok(self.project(&entry))
    }

    pub(crate) fn declared_entry(&self, root: &Path, manifest: &Manifest) -> Result<PathBuf, &'static str> {
        if self.checking_entry && (!input_path(&manifest.package.entry)
            || !manifest.package.entry.ends_with(".wang"))
        {
            return Err(CHECK_OWNER);
        }
        Ok(manifest.entry_path(root))
    }

    // Applies to file imports as well as the entry and declared local package
    // imports. A parent path must never silently acquire another package.
    pub(crate) fn validate_source(
        &self, owner: &Path, requested: &Path, canonical: &Path,
    ) -> Result<(), &'static str> {
        let refused = self.owner_error();
        if requested != canonical
            || canonical.extension().is_none_or(|ext| ext != "wang")
            || relative_id(&self.root, canonical).is_none_or(|id| !input_path(&id))
            || self.root.admit_file(canonical).ok().as_deref() != Some(canonical)
            || !ordinary_metadata(canonical).map_err(|_| refused)?.is_some_and(|meta| meta.is_file())
        { return Err(refused); }
        let deepest = canonical.ancestors().skip(1).find(|dir| self.manifests.contains_key(*dir));
        if deepest != Some(owner) { return Err(refused); }
        let relative = canonical.strip_prefix(owner).map_err(|_| refused)?;
        if relative.components().any(|part| part.as_os_str().to_str().is_none_or(testing::skipped_dir)) {
            return Err(refused);
        }
        self.validate_boundaries(canonical.parent().ok_or(refused)?)
    }

    fn validate_boundaries(&self, start: &Path) -> Result<(), &'static str> {
        let refused = self.owner_error();
        for directory in start.ancestors() {
            // An independently declared member can be under another declared
            // member, but never under a different nested workspace marker.
            if directory == self.root.path() { break; }
            if ordinary_metadata(&directory.join(PROJECT_FILE)).map_err(|_| refused)?.is_some()
                || (!self.manifests.contains_key(directory)
                    && ordinary_metadata(&directory.join("wang.toml")).map_err(|_| refused)?.is_some())
            { return Err(refused); }
        }
        Ok(())
    }

    pub(crate) fn test_files(&self) -> Result<Vec<SelectedTestFile>, String> {
        if LocalWorkspaceRoot::open(self.root.path()).ok().as_ref().map(LocalWorkspaceRoot::path) != Some(self.root.path())
            || canonical_dir(&self.root, &self.selected).as_deref() != Some(self.selected.as_path())
        { return Err(OWNER.into()); }
        self.validate_boundaries(&self.selected)?;
        let mut out = Vec::new();
        let mut entries = 0;
        self.walk(&self.selected, &mut entries, &mut out)?;
        out.sort_by(|a, b| a.file.cmp(&b.file));
        Ok(out)
    }

    fn walk(&self, directory: &Path, entries: &mut usize, out: &mut Vec<SelectedTestFile>) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for entry in fs::read_dir(directory).map_err(|_| OWNER)? {
            *entries += 1;
            if *entries > MAX_ENTRIES { return Err(LIMIT.into()); }
            let entry = entry.map_err(|_| OWNER)?;
            let name = entry.file_name();
            let exact = name.to_str().ok_or(OWNER)?;
            let folded = exact.to_ascii_lowercase();
            if !seen.insert(folded.clone()) { return Err(OWNER.into()); }
            if testing::skipped_dir(exact) { continue; }
            let path = entry.path();
            let metadata = ordinary_metadata(&path).map_err(|_| OWNER)?.ok_or(OWNER)?;
            if matches!(folded.as_str(), "wang.toml" | PROJECT_FILE) {
                if directory != self.selected || exact != folded || !metadata.is_file()
                    || (exact == PROJECT_FILE && self.selected != self.root.path())
                { return Err(OWNER.into()); }
                continue;
            }
            if metadata.is_dir() {
                if self.manifests.contains_key(&path) { continue; }
                if relative_id(&self.root, &path).is_none_or(|id| !input_path(&id))
                    || canonical_dir(&self.root, &path).as_deref() != Some(path.as_path())
                { return Err(OWNER.into()); }
                self.walk(&path, entries, out)?;
            } else if !metadata.is_file() {
                return Err(OWNER.into());
            } else if folded.ends_with(".test.wang") {
                if !exact.ends_with(".test.wang") { return Err(OWNER.into()); }
                if out.len() >= MAX_TEST_FILES { return Err(LIMIT.into()); }
                self.validate_source(&self.selected, &path, &path.canonicalize().map_err(|_| OWNER)?)?;
                let file = testing::portable_test_label(path.strip_prefix(&self.selected).map_err(|_| OWNER)?)?;
                let group = file.strip_suffix(".test.wang").expect("selected suffix").to_owned();
                out.push(SelectedTestFile { path, file, group });
            }
        }
        Ok(())
    }

    pub(crate) fn require_current_sources(&self, build: &Build) -> Result<(), String> {
        let stale = if self.checking_entry { CHECK_SOURCE_STALE } else { TEST_SOURCE_STALE };
        // Program module rows name the exact filesystem sources consumed by
        // the checker. Embedded sources are not files and never reopened.
        for module in &build.program.modules {
            let path = &module.source.path;
            if path.starts_with("<wang-stdlib>") { continue; }
            self.validate_source(&module.package_root, path, path)?;
            let current = crate::loader::read_refactor_text(path, module.source.text.len())
                .map_err(|_| stale)?;
            if current.as_bytes() != module.source.text.as_bytes() { return Err(stale.into()); }
        }
        Ok(())
    }

    pub(crate) fn require_current_config(&self) -> Result<(), String> {
        self.require_current_config_with(None)
    }

    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn require_current_affected_config(
        &self,
        custody: &crate::manifest::portable_release::offline_input::AffectedWorkspaceRoot<'_>,
    ) -> Result<(), String> {
        self.require_current_config_with(Some(&|root, path| read_affected_config(custody, root, path)))
    }

    fn require_current_config_with(&self, read: Option<&PlanConfigRead<'_>>) -> Result<(), String> {
        for (path, expected) in &self.configs {
            let current = match read {
                Some(read) => read(&self.root, path).ok(),
                None if self.root.admit_file(path).ok().as_ref() == Some(path)
                    && path.canonicalize().ok().as_ref() == Some(path) =>
                    read_manifest(&self.root, path).ok(),
                None => None,
            };
            if current.as_ref() != Some(expected) {
                return Err((if self.checking_entry { CHECK_STALE } else { STALE }).into());
            }
        }
        Ok(())
    }
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
fn read_affected_config(
    custody: &crate::manifest::portable_release::offline_input::AffectedWorkspaceRoot<'_>,
    root: &LocalWorkspaceRoot, path: &Path,
) -> Result<String, ()> {
    if root.path() != custody.path() { return Err(()); }
    if path == root.path().join(PROJECT_FILE) {
        // Already held by the caller across this entire check.
        return std::str::from_utf8(custody.marker()).map(str::to_owned).map_err(|_| ());
    }
    custody.read_member_config(path).map_err(|_| ())
}
