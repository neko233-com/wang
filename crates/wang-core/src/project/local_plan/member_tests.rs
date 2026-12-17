//! Only for explicit, locally owned and quiescent workspaces. No hooks or acquisition.
use super::{canonical_dir, ordinary_metadata, plan_observed, read_manifest, relative_id, Issue, PROJECT_FILE};
use super::affected::input_path;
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

pub(crate) struct ExplicitMembers {
    pub(crate) root: LocalWorkspaceRoot,
    configs: BTreeMap<PathBuf, String>,
    pub(crate) manifests: BTreeMap<PathBuf, Manifest>,
    pub(crate) edges: BTreeMap<PathBuf, BTreeMap<String, PathBuf>>,
    selected: PathBuf,
}

impl ExplicitMembers {
    pub(crate) fn open(path: &Path, id: &str, profile: Option<&str>) -> Result<Self, String> {
        let mut configs = BTreeMap::new();
        let mut manifests = BTreeMap::new();
        let (root, plan, has_hooks) = plan_observed(path, profile, |file, text, manifest| {
            configs.insert(file.to_owned(), text.to_owned());
            if let Some(manifest) = manifest {
                manifests.insert(file.parent().expect("direct member manifest").to_owned(), manifest.clone());
            }
        }).map_err(|issue: Issue| format!("{}: {}", issue.code, issue.message))?;
        if has_hooks { return Err(DECLARATION.into()); }
        let mut labels = BTreeMap::new();
        let mut folded = BTreeSet::new();
        for member in &plan.members {
            if (member.path != "." && (!input_path(&member.path) ||
                member.path.split('/').any(testing::skipped_dir)))
                || !folded.insert(member.path.to_ascii_lowercase())
            { return Err(OWNER.into()); }
            let directory = canonical_dir(&root, &root.path().join(&member.path)).ok_or(OWNER)?;
            if relative_id(&root, &directory).as_deref() != Some(member.path.as_str())
                || !manifests.contains_key(&directory) { return Err(OWNER.into()); }
            labels.insert(member.path.as_str(), directory);
        }
        let selected = labels.get(id).ok_or("E_WORKSPACE_TEST_MEMBER: unknown canonical workspace member ID")?.clone();
        let edges = plan.members.iter().map(|member| (
            labels[member.path.as_str()].clone(),
            member.dependencies.iter().map(|(alias, target)|
                (alias.clone(), labels[target.as_str()].clone())).collect(),
        )).collect();
        let admitted = Self { root, configs, manifests, edges, selected };
        admitted.require_current_config()?;
        Ok(admitted)
    }

    pub(crate) fn project(&self, path: &Path) -> Project {
        Project {
            root: self.selected.clone(),
            entry: path.to_owned(),
            manifest: self.manifests[&self.selected].clone(),
            single_file: false,
        }
    }

    // Applies to file imports as well as the entry and declared local package
    // imports. A parent path must never silently acquire another package.
    pub(crate) fn validate_source(
        &self, owner: &Path, requested: &Path, canonical: &Path,
    ) -> Result<(), &'static str> {
        if requested != canonical
            || canonical.extension().is_none_or(|ext| ext != "wang")
            || relative_id(&self.root, canonical).is_none_or(|id| !input_path(&id))
            || self.root.admit_file(canonical).ok().as_deref() != Some(canonical)
            || !ordinary_metadata(canonical).map_err(|_| OWNER)?.is_some_and(|meta| meta.is_file())
        { return Err(OWNER); }
        let deepest = canonical.ancestors().skip(1).find(|dir| self.manifests.contains_key(*dir));
        if deepest != Some(owner) { return Err(OWNER); }
        let relative = canonical.strip_prefix(owner).map_err(|_| OWNER)?;
        if relative.components().any(|part| part.as_os_str().to_str().is_none_or(testing::skipped_dir)) {
            return Err(OWNER);
        }
        self.validate_boundaries(canonical.parent().ok_or(OWNER)?)
    }

    fn validate_boundaries(&self, start: &Path) -> Result<(), &'static str> {
        for directory in start.ancestors() {
            // An independently declared member can be under another declared
            // member, but never under a different nested workspace marker.
            if directory == self.root.path() { break; }
            if ordinary_metadata(&directory.join(PROJECT_FILE)).map_err(|_| OWNER)?.is_some()
                || (!self.manifests.contains_key(directory)
                    && ordinary_metadata(&directory.join("wang.toml")).map_err(|_| OWNER)?.is_some())
            { return Err(OWNER); }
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

    pub(crate) fn require_current_config(&self) -> Result<(), String> {
        for (path, expected) in &self.configs {
            if self.root.admit_file(path).ok().as_ref() != Some(path)
                || path.canonicalize().ok().as_ref() != Some(path)
                || read_manifest(&self.root, path).ok().as_ref() != Some(expected)
            {
                return Err(STALE.into());
            }
        }
        Ok(())
    }
}
