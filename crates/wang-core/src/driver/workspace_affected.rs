//! Explicit affected entry checking over one observed, bounded local workspace.
//! Not a build, a test selector, a skip receipt, or a hostile-filesystem lock.

use std::{
    collections::{btree_map::Entry, BTreeMap},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use super::{check_admitted_workspace_entry, workspace_check_error};
use crate::{
    loader::{load_affected_workspace_member, LoadedProject, REFACTOR_SOURCE_BYTES},
    manifest::portable_release::offline_input::{with_affected_workspace_root, AffectedWorkspaceRoot},
    project::local_plan::{Affected, ExplicitMembers},
    source::Diagnostic,
};

const MAX_READ_BYTES: usize = 64 * 1024 * 1024;
const MAX_ROWS: usize = 4096;

const STALE: &str = "E_WORKSPACE_CHECK_STALE: a selected source or observed workspace input changed";
const LIMIT: &str = "E_WORKSPACE_AFFECTED_LIMIT: the selected checked source witness exceeds its budget";
const UNCONSUMED: &str = "E_WORKSPACE_AFFECTED_UNCONSUMED: a reported change is not in the selected checked entry readset";
const SOURCE: &str = "E_WORKSPACE_AFFECTED_SOURCE: expected a bounded ordinary selected source under its exact workspace owner";

pub struct AffectedMemberFailure {
    pub member: String,
    pub diagnostics: Vec<Diagnostic>,
}

pub struct WorkspaceAffectedCheck {
    // Diagnostic rendering context only; not serialized by the CLI.
    pub root: PathBuf,
    pub impact: Affected,
    pub checked: Vec<String>,
    pub unselected: Vec<String>,
    pub not_attempted: Vec<String>,
    pub failure: Option<AffectedMemberFailure>,
}

struct Seen {
    owner: PathBuf,
    length: usize,
    digest: [u8; 32],
    consumed: bool,
}

#[derive(Default)]
struct Readset {
    paths: BTreeMap<PathBuf, Seen>,
    consumed_bytes: usize,
    consumed_rows: usize,
}

impl Readset {
    fn note(&mut self, owner: &Path, path: &Path, bytes: &[u8], consumed: bool) -> Result<(), &'static str> {
        self.consumed_rows = self.consumed_rows.checked_add(1).filter(|n| *n <= MAX_ROWS).ok_or(LIMIT)?;
        self.consumed_bytes = self.consumed_bytes.checked_add(bytes.len()).filter(|n| *n <= MAX_READ_BYTES).ok_or(LIMIT)?;
        let digest: [u8; 32] = Sha256::digest(bytes).into();
        match self.paths.entry(path.to_owned()) {
            Entry::Vacant(entry) => {
                entry.insert(Seen { owner: owner.to_owned(), length: bytes.len(), digest, consumed });
            }
            Entry::Occupied(mut entry) => {
                let seen = entry.get_mut();
                if seen.owner.as_path() != owner || seen.length != bytes.len() || seen.digest != digest {
                    return Err(STALE);
                }
                seen.consumed |= consumed;
            }
        }
        Ok(())
    }

    fn seed_changes(&mut self, custody: &AffectedWorkspaceRoot<'_>,
        members: &ExplicitMembers, impact: &Affected,
    ) -> Result<(), &'static str> {
        for changed in impact.changed.iter().filter(|path| path.ends_with(".wang")) {
            // Already classified and resolved as an exact changed relative
            // file against this same observed declared workspace graph.
            let path = members.root.path().join(changed);
            let owner = path.ancestors().skip(1).find(|parent| members.manifests.contains_key(*parent))
                .ok_or(STALE)?;
            let raw = custody.read_source(members, owner, &path, REFACTOR_SOURCE_BYTES)
                .map_err(|_| SOURCE)?;
            self.note(owner, &path, raw.as_bytes(), false)?;
        }
        Ok(())
    }

    fn observe_loaded(&mut self, members: &ExplicitMembers, loaded: &LoadedProject) -> Result<(), &'static str> {
        for unit in &loaded.modules {
            // Same embedded source skip as the existing member source recheck.
            let path = &unit.source.path;
            if path.starts_with("<wang-stdlib>") { continue; }
            members.validate_source(&unit.package_root, path, path)?;
            self.note(&unit.package_root, path, unit.source.text.as_bytes(), true)?;
        }
        Ok(())
    }

    fn recheck(&self, custody: &AffectedWorkspaceRoot<'_>,
        members: &ExplicitMembers, require_consumed: bool,
    ) -> Result<(), &'static str> {
        for (path, seen) in &self.paths {
            if require_consumed && !seen.consumed { return Err(UNCONSUMED); }
            // Same hold and byte bounds as admission, but acquire fresh
            // identities; readset authority is the checked owner/path/bytes.
            let raw = custody.read_source(members, &seen.owner, path, seen.length)
                .map_err(|_| STALE)?;
            let now: [u8; 32] = Sha256::digest(raw.as_bytes()).into();
            if raw.len() != seen.length || now != seen.digest { return Err(STALE); }
        }
        Ok(())
    }
}

fn check_held(
    custody: AffectedWorkspaceRoot<'_>, changed: &[PathBuf],
) -> Result<WorkspaceAffectedCheck, Vec<Diagnostic>> {
    let path = custody.path();
    let (mut members, impact, unselected) = ExplicitMembers::open_affected(path, changed, &custody)
        .map_err(|message| workspace_check_error(&message))?;
    if members.root.path() != path || !members.observed_workspace_marker_is(custody.marker()) {
        return Err(workspace_check_error(STALE));
    }
    let mut readset = Readset::default();
    readset.seed_changes(&custody, &members, &impact).map_err(workspace_check_error)?;
    let selected = impact.ready_batches.iter().flatten().cloned().collect::<Vec<_>>();
    let mut checked = Vec::new();
    let mut failure = None;
    for label in &selected {
        // Reselect against exactly the same stored roots, manifests, aliases
        // and edges; in particular there is no per-member plan reconstruction.
        members.select_member(label).map_err(|message| workspace_check_error(&message))?;
        let (project, loaded) = match members.entry_project().map_err(workspace_check_error)
            .and_then(|project| {
                let loaded = load_affected_workspace_member(&project, &members, &custody)?;
                Ok((project, loaded))
            })
        {
            Ok(pair) => pair,
            Err(diagnostics) => {
                failure = Some(AffectedMemberFailure { member: label.clone(), diagnostics });
                break;
            }
        };
        readset.observe_loaded(&members, &loaded).map_err(workspace_check_error)?;
        match check_admitted_workspace_entry(&project, None, loaded) {
            Ok(_) => checked.push(label.clone()),
            Err(diagnostics) => {
                failure = Some(AffectedMemberFailure { member: label.clone(), diagnostics });
                break;
            }
        }
    }
    readset.recheck(&custody, &members, failure.is_none()).map_err(workspace_check_error)?;
    members.require_current_affected_config(&custody)
        .map_err(|message| workspace_check_error(&message))?;
    let not_attempted = selected.into_iter().skip(checked.len() + (failure.is_some() as usize)).collect();
    Ok(WorkspaceAffectedCheck { root: path.to_owned(), impact, checked, unselected, not_attempted, failure })
}

pub fn check_workspace_affected(
    path: &Path, changed: &[PathBuf],
) -> Result<WorkspaceAffectedCheck, Vec<Diagnostic>> {
    with_affected_workspace_root(path, |root| check_held(root, changed))
        .map_err(|_| workspace_check_error("E_WORKSPACE_AFFECTED_ROOT: expected a fixed local workspace with an ordinary descriptor"))?
}
