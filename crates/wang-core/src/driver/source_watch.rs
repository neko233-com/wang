use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use sha2::{Digest, Sha256};

use super::{build_from_loaded, Build, BuildPolicy};
use crate::checker::{self, BodyProofs, CheckedModule, CheckedProject, ModuleUnit, WatchBodyCheck, WatchBodyStats};
use crate::loader::{self, ParseCache, ParseStats};
use crate::manifest::Project;
use crate::source::{Diagnostic, SourceFile};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WatchCheckStats {
    pub hits: u64,
    /// Calls to the checker, including failing calls. Loader failures do not count.
    pub checks: u64,
}

// Only validated locks appear here. NotFound is an observed absence, not
// a failed read or an unvisited package. Keys match the loader's watch paths.
type LockInputs = BTreeMap<PathBuf, Fingerprint>;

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
    failed_watch: Option<FailedSourceWatch>,
}

/// Actual inputs from a single failed watch attempt, not a checked graph.
pub struct FailedSourceWatch {
    paths: Vec<PathBuf>,
    sources: HashMap<PathBuf, Fingerprint>,
    locks: LockInputs,
    missing_leaves: Vec<PathBuf>,
}

impl FailedSourceWatch {
    fn record(
        paths: Vec<PathBuf>,
        sources: Vec<Arc<SourceFile>>,
        missing_leaves: Vec<PathBuf>,
        locks: LockInputs,
    ) -> Self {
        let sources = sources.into_iter().map(|source| {
            (source.path.clone(), Fingerprint::Bytes(Sha256::digest(source.text.as_bytes()).into()))
        }).collect();
        Self { paths, sources, missing_leaves, locks }
    }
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

    /// Record a CLI snapshot from this session's matching checked inputs.
    /// A detached build must not inherit a different generation's lock map.
    pub fn snapshot_for_build(
        &self,
        build: &Build,
        before: Option<&SourceWatchSnapshot>,
    ) -> SourceWatchSnapshot {
        let locks = self.last.as_ref()
            .filter(|last| last.program.ptr_eq(&Arc::downgrade(&build.program)))
            .map(|last| &last.locks);
        SourceWatchSnapshot::with_locks(build, before, locks)
    }

    pub fn build_project(
        &mut self,
        project: &Project,
        profile: Option<&str>,
    ) -> Result<Build, Vec<Diagnostic>> {
        // Every attempt reads and verifies config, resolves all imports and
        // authorizes them before the session may consider a checked hit.
        self.failed_watch = None;
        let mut failed_load = loader::FailedWatchLoad::default();
        let mut loaded = match loader::load_watch_snapshot(project, profile, &mut self.parse, &mut failed_load) {
            Ok(loaded) => loaded,
            Err(diagnostics) => {
                let paths = failed_load.local_sources.iter().map(|source| source.path.clone()).collect();
                let mut attempt = FailedSourceWatch::record(
                    paths, failed_load.local_sources, failed_load.missing_leaves, LockInputs::new(),
                );
                for (path, digest) in failed_load.invalid_utf8 {
                    attempt.paths.push(path.clone());
                    attempt.sources.insert(path, Fingerprint::Bytes(digest));
                }
                self.failed_watch = Some(attempt);
                return Err(diagnostics);
            }
        };
        let locks: LockInputs = loaded.consumed_configs.take()
            .expect("source watch records consumed locks").into_iter()
            .map(|config| {
                let lock = config.lock_digest.map_or(
                    Fingerprint::Unavailable(io::ErrorKind::NotFound), Fingerprint::Bytes,
                );
                (config.root.join("wang.lock"), lock)
            }).collect();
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
            // Retain the actual parsed inputs only until this check resolves.
            let sources = loaded.modules.iter().map(|module| Arc::clone(&module.source)).collect();
            let checked = checker::check_with_watch_bodies(
                std::mem::take(&mut loaded.modules), loaded.entry, policy.allowed.as_ref(),
                watch.as_mut(),
            );
            if let Some(watch) = &watch {
                self.bodies.checked = self.bodies.checked.saturating_add(watch.stats.checked);
                self.bodies.replayed = self.bodies.replayed.saturating_add(watch.stats.replayed);
                self.bodies.elapsed_us = self.bodies.elapsed_us.saturating_add(watch.stats.elapsed_us);
            }
            let program = match checked {
                Ok(checked) => Arc::new(checked),
                Err(diagnostics) => {
                    self.failed_watch = Some(FailedSourceWatch::record(
                        loaded.watch_paths, sources, Vec::new(), locks,
                    ));
                    return Err(diagnostics);
                }
            };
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

    /// Consume failure observations from the original attempt without a
    /// second resolution or syntax parse.
    pub fn take_failed_watch(&mut self) -> Option<FailedSourceWatch> {
        self.failed_watch.take()
    }
}

fn same_module(current: &ModuleUnit, checked: &CheckedModule) -> bool {
    // Destructure exhaustively so a new checker module input gets reviewed
    // here. Parsed AST is determined by exact source bytes in this process.
    let ModuleUnit { id, path, source, ast: _, aliases, source_file_aliases, package_root, is_dep } = current;
    *id == checked.id
        && *path == checked.path
        && *is_dep == checked.is_dep
        && *package_root == checked.package_root
        && *aliases == checked.aliases
        && *source_file_aliases == checked.source_file_aliases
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
pub struct SourceWatchSnapshot {
    content: HashMap<PathBuf, Fingerprint>,
    missing_leaves: HashMap<PathBuf, bool>,
}

impl SourceWatchSnapshot {
    pub fn capture(paths: &[PathBuf]) -> Self {
        Self {
            content: paths.iter().map(|path| (path.clone(), Fingerprint::read(path))).collect(),
            missing_leaves: HashMap::new(),
        }
    }

    pub fn recapture(&self) -> Self {
        Self {
            content: self.content.keys().map(|path| (path.clone(), Fingerprint::read(path))).collect(),
            missing_leaves: self.missing_leaves.keys().map(|path| {
                // Watch only presence of an ordinary file, not the bytes of
                // an unvalidated import. A moved/rebound parent is not the
                // canonical directory that the original attempt resolved.
                let present = path.parent().is_some_and(|parent| {
                    std::fs::canonicalize(parent).is_ok_and(|canonical| canonical == parent)
                        && std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
                });
                (path.clone(), present)
            }).collect(),
        }
    }

    /// The baseline of a checked build is the exact source bytes that it
    /// consumed, including files newly introduced by an import edit. A disk
    /// sample taken after parsing could otherwise acknowledge unseen edits.
    ///
    /// For builds not associated with a session, retain prior configuration
    /// samples where available. Source watch should use
    /// [`SourceWatchSession::snapshot_for_build`] for validated lock evidence.
    pub fn for_build(build: &Build, before: Option<&Self>) -> Self {
        Self::with_locks(build, before, None)
    }

    fn with_locks(build: &Build, before: Option<&Self>, locks: Option<&LockInputs>) -> Self {
        let sources: HashMap<_, _> = build.program.modules.iter()
            .map(|module| (&module.source.path, &module.source.text))
            .collect();
        let content = build.watch_paths.iter().map(|path| {
            let fingerprint = match sources.get(path) {
                Some(text) => Fingerprint::Bytes(Sha256::digest(text.as_bytes()).into()),
                None => locks.and_then(|inputs| inputs.get(path)).copied()
                    .unwrap_or_else(|| Self::previous_or_read(before, path)),
            };
            (path.clone(), fingerprint)
        }).collect();
        Self { content, missing_leaves: HashMap::new() }
    }

    /// Retry against the last checked paths and this failed attempt only.
    /// Validated locks take precedence over the pre-attempt sample. A newly read
    /// source uses the exact bytes consumed, not an after-the-fact sample.
    pub fn after_failed_attempt(&self, checked_paths: &[PathBuf], failed: Option<FailedSourceWatch>) -> Self {
        let mut content: HashMap<_, _> = checked_paths.iter().map(|path| {
            (path.clone(), Self::previous_or_read(Some(self), path))
        }).collect();
        let mut missing_leaves = HashMap::new();
        if let Some(failed) = failed {
            for path in failed.paths {
                let fingerprint = failed.locks.get(&path)
                    .or_else(|| self.content.get(&path))
                    .or_else(|| failed.sources.get(&path))
                    .copied().unwrap_or_else(|| Fingerprint::read(&path));
                content.insert(path, fingerprint);
            }
            // The resolver observed these exact leaves missing. Do not take
            // a later disk baseline which could acknowledge the file's save.
            for path in failed.missing_leaves {
                if !content.contains_key(&path) {
                    missing_leaves.insert(path, false);
                }
            }
        }
        Self { content, missing_leaves }
    }

    fn previous_or_read(before: Option<&Self>, path: &Path) -> Fingerprint {
        before.and_then(|snapshot| snapshot.content.get(path).copied())
            .unwrap_or_else(|| Fingerprint::read(path))
    }
}
