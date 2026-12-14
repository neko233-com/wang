use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use sha2::{Digest, Sha256};

use super::{build_from_loaded, Build, BuildPolicy};
use crate::checker::{self, BodyProofs, CheckedModule, CheckedProject, ModuleUnit, WatchBodyCheck, WatchBodyStats};
use crate::loader::{self, ParseCache, ParseStats};
use crate::manifest::Project;
use crate::source::Diagnostic;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WatchCheckStats {
    pub hits: u64,
    /// Calls to the checker, including failing calls. Loader failures do not count.
    pub checks: u64,
}

type LockInputs = Vec<(PathBuf, Option<[u8; 32]>)>;

struct LastCheck {
    program: Weak<CheckedProject>,
    profile: Option<String>,
    policy: BuildPolicy,
    locks: LockInputs,
    body_proofs: Option<BodyProofs>,
}

/// One process-local filesystem source-watch session. Does not keep old
/// checked/VM generations alive or offer a persistent artifact identity.
#[derive(Default)]
pub struct SourceWatchSession {
    parse: ParseCache,
    last: Option<LastCheck>,
    checks: WatchCheckStats,
    body_mode: Option<bool>,
    bodies: WatchBodyStats,
}

impl SourceWatchSession {
    /// Enable closed body replay, or (false) only count ordinary body checks.
    pub fn with_body_replay(reuse: bool) -> Self {
        Self { body_mode: Some(reuse), ..Self::default() }
    }

    pub fn body_stats(&self) -> Option<WatchBodyStats> {
        self.body_mode.map(|_| self.bodies)
    }

    pub fn parse_stats(&self) -> ParseStats {
        self.parse.stats()
    }

    pub fn check_stats(&self) -> WatchCheckStats {
        self.checks
    }

    pub fn build_project(
        &mut self,
        project: &Project,
        profile: Option<&str>,
    ) -> Result<Build, Vec<Diagnostic>> {
        // Every attempt reads and verifies config, resolves all imports and
        // authorizes them before the session may consider a checked hit.
        let mut loaded = loader::load_config_snapshot(project, profile, Some(&mut self.parse))?;
        let locks: LockInputs = loaded.consumed_configs.take()
            .expect("source watch records consumed locks").into_iter()
            .map(|config| (config.root, config.lock_digest)).collect();
        let policy = BuildPolicy::for_project(project, profile);
        let eligible = self.last.as_ref()
            .filter(|last| last.profile.as_deref() == profile && last.policy == policy && last.locks == locks);
        let prior = eligible.and_then(|last| last.program.upgrade());
        let exact = prior.as_ref().filter(|program| {
            program.entry == loaded.entry
                && program.modules.len() == loaded.modules.len()
                && loaded.modules.iter().zip(&program.modules)
                    .all(|(current, checked)| same_module(current, checked))
        });
        let program = if let Some(program) = exact {
            self.checks.hits = self.checks.hits.saturating_add(1);
            Arc::clone(program)
        } else {
            self.checks.checks = self.checks.checks.saturating_add(1);
            let previous_bodies = prior.as_deref()
                .zip(eligible.and_then(|last| last.body_proofs.as_ref()));
            let mut watch = self.body_mode.map(|reuse| WatchBodyCheck::new(
                reuse, previous_bodies, &loaded.modules, loaded.entry,
            ));
            let checked = checker::check_with_watch_bodies(
                std::mem::take(&mut loaded.modules), loaded.entry, policy.allowed.as_ref(),
                watch.as_mut(),
            );
            if let Some(watch) = &watch {
                self.bodies.checked = self.bodies.checked.saturating_add(watch.stats.checked);
                self.bodies.replayed = self.bodies.replayed.saturating_add(watch.stats.replayed);
                self.bodies.elapsed_us = self.bodies.elapsed_us.saturating_add(watch.stats.elapsed_us);
            }
            let program = Arc::new(checked?);
            self.last = Some(LastCheck {
                program: Arc::downgrade(&program),
                profile: profile.map(str::to_owned),
                policy: BuildPolicy { allowed: policy.allowed.clone(), pruned: policy.pruned.clone() },
                locks,
                body_proofs: watch.and_then(WatchBodyCheck::into_proofs),
            });
            program
        };
        Ok(build_from_loaded(project, loaded, program, policy))
    }

    /// Recover watch paths after a failed check; never reads or updates the
    /// semantic hit state. Keep the already loaded syntax cache warm.
    pub fn discover_watch_paths(&mut self, project: &Project, profile: Option<&str>) -> Option<Vec<PathBuf>> {
        loader::load_cached(project, profile, &mut self.parse).ok().map(|loaded| loaded.watch_paths)
    }
}

fn same_module(current: &ModuleUnit, checked: &CheckedModule) -> bool {
    // Destructure exhaustively so a new checker module input gets reviewed
    // here. Parsed AST is determined by exact source bytes in this process.
    let ModuleUnit { id, path, source, ast: _, aliases, package_root, is_dep } = current;
    *id == checked.id
        && *path == checked.path
        && *is_dep == checked.is_dep
        && *package_root == checked.package_root
        && *aliases == checked.aliases
        && (Arc::ptr_eq(source, &checked.source)
            || (source.path == checked.source.path && source.text == checked.source.text))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fingerprint {
    Bytes([u8; 32]),
    Unavailable(io::ErrorKind),
}

impl Fingerprint {
    fn read(path: &Path) -> Self {
        Self::read_file(path).unwrap_or_else(|error| Self::Unavailable(error.kind()))
    }

    fn read_file(path: &Path) -> io::Result<Self> {
        if !path.metadata()?.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular watch input"));
        }
        let mut file = File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0; 8192];
        loop {
            let count = match file.read(&mut buffer) {
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
        }
        Ok(Self::Bytes(hasher.finalize().into()))
    }
}

/// Disk content observed by a single CLI source-watch loop, not an artifact cache.
#[derive(Debug, Eq, PartialEq)]
pub struct SourceWatchSnapshot(HashMap<PathBuf, Fingerprint>);

impl SourceWatchSnapshot {
    pub fn capture(paths: &[PathBuf]) -> Self {
        Self(paths.iter().map(|path| (path.clone(), Fingerprint::read(path))).collect())
    }

    /// The baseline of a checked build is the exact source bytes that it
    /// consumed, including files newly introduced by an import edit. A disk
    /// sample taken after parsing could otherwise acknowledge unseen edits.
    ///
    /// For previously observed manifest/lock paths keep the *pre-attempt*
    /// sample, so changes during the build remain eligible for another poll.
    pub fn for_build(build: &Build, before: Option<&Self>) -> Self {
        let sources: HashMap<_, _> = build.program.modules.iter()
            .map(|module| (&module.source.path, &module.source.text))
            .collect();
        Self(build.watch_paths.iter().map(|path| {
            let fingerprint = match sources.get(path) {
                Some(text) => Fingerprint::Bytes(Sha256::digest(text.as_bytes()).into()),
                None => Self::previous_or_read(before, path),
            };
            (path.clone(), fingerprint)
        }).collect())
    }

    /// After a failed attempt, retain the pre-attempt readings for any paths
    /// that remain watched; take a first reading only for newly found paths.
    pub fn keep_paths(&self, paths: &[PathBuf]) -> Self {
        Self(paths.iter().map(|path| {
            (path.clone(), Self::previous_or_read(Some(self), path))
        }).collect())
    }

    fn previous_or_read(before: Option<&Self>, path: &Path) -> Fingerprint {
        before.and_then(|snapshot| snapshot.0.get(path).copied())
            .unwrap_or_else(|| Fingerprint::read(path))
    }
}
