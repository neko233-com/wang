use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

pub(crate) mod identity_lock;

fn default_version() -> String {
    "0.1.0".to_string()
}

fn default_entry() -> String {
    "src/main.wang".to_string()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackageInfo {
    /// Explicit namespace for stable symbol queries, not a dependency alias.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable_id: Option<String>,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_entry")]
    pub entry: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub authors: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Dependency {
    pub git: Option<String>,
    pub tag: Option<String>,
    pub branch: Option<String>,
    pub path: Option<String>,
}

/// Lifecycle hooks declared in `[build]` of `wang.toml`. Each value is a
/// relative path to a Wang script executed by the interpreter; shell commands
/// are intentionally not supported.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BuildHooks {
    /// Script run before the build/test/pack operation.
    #[serde(default)]
    pub before: Option<String>,
    /// Script run after the operation completes successfully.
    #[serde(default)]
    pub after: Option<String>,
    /// Script run when the main operation fails.
    #[serde(default)]
    pub on_fail: Option<String>,
}

/// One named module profile: an allow list and a deny list that override the
/// default `[modules]` section when selected via `--profile <name>`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ModuleProfile {
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub deny: Vec<String>,
}

/// Module capability gate declared in `[modules]` of `wang.toml`.
///
/// Resolution rules: `deny` always wins over `allow`; a named profile replaces
/// the default allow list and unions its deny list with the base deny list; a
/// module absent from every active allow list is treated as disabled.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ModulePolicy {
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub deny: Vec<String>,
    #[serde(default)]
    pub profiles: BTreeMap<String, ModuleProfile>,
}

impl ModulePolicy {
    /// A policy with no allow/deny/profiles is the open default: it must not
    /// restrict any module, so existing packages keep compiling.
    pub fn is_default(&self) -> bool {
        self.allow.is_empty() && self.deny.is_empty() && self.profiles.is_empty()
    }

    /// Modules permitted under the selected profile (after deny subtraction).
    pub fn effective_allow(&self, profile: Option<&str>) -> BTreeSet<String> {
        let allow: BTreeSet<String> = match profile.and_then(|name| self.profiles.get(name)) {
            Some(profile) => profile.allow.iter().cloned().collect(),
            None => self.allow.iter().cloned().collect(),
        };
        let mut deny: BTreeSet<String> = self.deny.iter().cloned().collect();
        if let Some(profile) = profile.and_then(|name| self.profiles.get(name)) {
            for module in &profile.deny {
                deny.insert(module.clone());
            }
        }
        allow.into_iter().filter(|module| !deny.contains(module)).collect()
    }

    /// Modules explicitly denied under the selected profile (base `deny` ∪
    /// profile `deny`). These are the names the AOT product MUST strip and
    /// must refuse to link; unlike [`effective_allow`] this stays populated
    /// even under an otherwise open policy.
    pub fn effective_deny(&self, profile: Option<&str>) -> BTreeSet<String> {
        let mut deny: BTreeSet<String> = self.deny.iter().cloned().collect();
        if let Some(profile) = profile.and_then(|name| self.profiles.get(name)) {
            for module in &profile.deny {
                deny.insert(module.clone());
            }
        }
        deny
    }

    /// Whether `module` may be loaded/called under the selected profile.
    pub fn is_allowed(&self, module: &str, profile: Option<&str>) -> bool {
        if self.is_default() {
            return true;
        }
        self.effective_allow(profile).contains(module)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Manifest {
    pub package: PackageInfo,
    #[serde(default)]
    pub dependencies: BTreeMap<String, Dependency>,
    #[serde(default)]
    pub build: Option<BuildHooks>,
    #[serde(default)]
    pub modules: ModulePolicy,
}

impl Manifest {
    pub fn load(root: &Path) -> Result<Manifest, String> {
        Self::load_with_text(root).map(|(manifest, _)| manifest)
    }

    pub(crate) fn load_with_text(root: &Path) -> Result<(Manifest, String), String> {
        let path = root.join("wang.toml");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        Ok((Self::parse(&path, &text)?, text))
    }

    fn parse(path: &Path, text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("invalid {}: {}", path.display(), e))
    }

    /// A discovered manifest is optional only when its directory entry does
    /// not exist. Never convert failed access or decoding into an open project.
    fn load_if_present(
        root: &Path,
        observer: &mut Option<&mut ManifestObserver<'_>>,
    ) -> Result<Option<Self>, String> {
        let path = root.join("wang.toml");
        let entry = match std::fs::symlink_metadata(&path) {
            Ok(entry) => entry,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("cannot inspect {}: {}", path.display(), error)),
        };
        // Preserve valid manifest links. A dangling link still counts as a
        // discovered entry and must not make the search continue upward.
        let target = if entry.file_type().is_symlink() {
            std::fs::metadata(&path)
                .map_err(|error| format!("cannot read {}: {}", path.display(), error))?
        } else {
            entry
        };
        if !target.is_file() {
            return Err(format!("cannot read {}: manifest is not a regular file", path.display()));
        }
        let Some(observe) = observer.as_mut() else {
            return Self::load(root).map(Some);
        };
        // Keep the bytes of a malformed manifest too. Never reopen after
        // discovery, and never convert a failed read into confirmed absence.
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        observe(root, Some(&bytes));
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| format!("cannot read {}: stream did not contain valid UTF-8", path.display()))?;
        Self::parse(&path, text).map(Some)
    }

    pub fn synthetic(name: &str, entry: &str) -> Manifest {
        Manifest {
            package: PackageInfo {
                stable_id: None,
                name: name.to_string(),
                version: "0.1.0".to_string(),
                entry: entry.to_string(),
                description: String::new(),
                authors: Vec::new(),
            },
            dependencies: BTreeMap::new(),
            build: None,
            modules: ModulePolicy::default(),
        }
    }

    pub fn entry_path(&self, root: &Path) -> PathBuf {
        root.join(&self.package.entry)
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    pub root: PathBuf,
    pub entry: PathBuf,
    pub manifest: Manifest,
    pub single_file: bool,
}

// Observe only the selected manifest or the synthetic root's confirmed
// absence. Missing intermediate paths in an ancestor search are not inputs.
pub(crate) type ManifestObserver<'a> = dyn FnMut(&Path, Option<&[u8]>) + 'a;

impl Project {
    pub fn discover(path: &Path) -> Result<Project, String> {
        Self::discover_observed(path, None)
    }

    pub(crate) fn discover_observed(
        path: &Path,
        mut observer: Option<&mut ManifestObserver<'_>>,
    ) -> Result<Project, String> {
        let path = if path.as_os_str().is_empty() {
            Path::new(".")
        } else {
            path
        };
        let metadata = std::fs::metadata(path)
            .map_err(|e| format!("cannot open {}: {}", path.display(), e))?;
        if metadata.is_file() {
            // A relative path's lexical parents end at "" and never reach
            // packages above the working directory. Anchor the search without
            // following a file symlink into a different package.
            let absolute = std::path::absolute(path)
                .map_err(|e| format!("cannot resolve {}: {}", path.display(), e))?;
            let start = absolute.parent()
                .ok_or_else(|| format!("file has no containing directory: {}", path.display()))?;
            let cwd = path.is_relative().then(std::env::current_dir).transpose()
                .map_err(|e| format!("cannot resolve working directory: {e}"))?;
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("main")
                .to_string();
            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("main.wang")
                .to_string();
            // Walk upward for the nearest `wang.toml` so files nested inside a
            // package (for example `tests/*.test.wang`) inherit its
            // `[dependencies]` instead of getting an empty synthetic manifest.
            let mut attached = None;
            for dir in start.ancestors() {
                // Keep relative diagnostics for manifest paths below cwd, but
                // never pass an empty project root to dependency resolution.
                let lookup = cwd.as_ref().and_then(|base| dir.strip_prefix(base).ok())
                    .filter(|relative| !relative.as_os_str().is_empty())
                    .unwrap_or(dir);
                if let Some(manifest) = Manifest::load_if_present(lookup, &mut observer)? {
                    attached = Some((dir.to_path_buf(), manifest));
                    break;
                }
            }
            return match attached {
                Some((root, mut manifest)) => {
                    // Keep the invoked file as the entry; the root manifest
                    // supplies package metadata and dependencies.
                    manifest.package.entry = file_name.clone();
                    Ok(Project {
                        root,
                        entry: path.to_path_buf(),
                        manifest,
                        single_file: true,
                    })
                }
                None => {
                    if let Some(observe) = observer.as_mut() {
                        observe(start, None);
                    }
                    let mut manifest = Manifest::synthetic(&name, &file_name);
                    manifest.package.entry = file_name;
                    Ok(Project {
                        root: start.to_path_buf(),
                        entry: path.to_path_buf(),
                        manifest,
                        single_file: true,
                    })
                }
            };
        }
        let root = path.to_path_buf();
        let manifest = if let Some(manifest) = Manifest::load_if_present(&root, &mut observer)? {
            manifest
        } else {
            if let Some(observe) = observer.as_mut() {
                observe(&root, None);
            }
            let entry = if root.join("src/main.wang").exists() {
                "src/main.wang"
            } else if root.join("main.wang").exists() {
                "main.wang"
            } else {
                return Err(format!(
                    "{} is not a Wang package: missing wang.toml or src/main.wang",
                    root.display()
                ));
            };
            let name = root
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("app")
                .to_string();
            Manifest::synthetic(&name, entry)
        };
        let entry = manifest.entry_path(&root);
        Ok(Project {
            root,
            entry,
            manifest,
            single_file: false,
        })
    }

    /// Reject an unknown `--profile` name up front; lists the profiles declared
    /// in the manifest's `[modules.profiles]`.
    pub fn validate_profile(&self, profile: Option<&str>) -> Result<(), String> {
        let Some(name) = profile else {
            return Ok(());
        };
        if self.manifest.modules.profiles.contains_key(name) {
            return Ok(());
        }
        let available: Vec<&str> = self
            .manifest
            .modules
            .profiles
            .keys()
            .map(|k| k.as_str())
            .collect();
        Err(format!(
            "unknown module profile `{}`; available profiles: {}",
            name,
            if available.is_empty() {
                "(none)".to_string()
            } else {
                available.join(", ")
            }
        ))
    }

    pub fn name(&self) -> &str {
        &self.manifest.package.name
    }

    /// Whether a module may be used under the selected `--profile` name.
    pub fn is_module_allowed(&self, module: &str, profile: Option<&str>) -> bool {
        self.manifest.modules.is_allowed(module, profile)
    }
}

pub fn wang_home() -> PathBuf {
    if let Ok(home) = std::env::var("WANG_HOME") {
        return PathBuf::from(home);
    }
    let base = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join(".wang")
}

pub fn package_cache_dir(git: &str, tag: Option<&str>) -> PathBuf {
    let mut name = git
        .trim_end_matches(".git")
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("ssh://")
        .replace(['/', ':', '\\', '@'], "-");
    if let Some(tag) = tag {
        name.push('-');
        name.push_str(tag);
    } else {
        name.push_str("-head");
    }
    wang_home().join("pkg").join(name)
}

/// Resolve one dependency to a package root, cloning public git tags into the
/// local Wang package cache the same way `go get` does.
pub fn resolve_dependency(root: &Path, dep: &Dependency) -> Result<PathBuf, String> {
    if let Some(path) = &dep.path {
        let resolved = root.join(path);
        return std::fs::canonicalize(&resolved)
            .map_err(|e| format!("cannot resolve path dependency {}: {}", resolved.display(), e));
    }
    let Some(git) = &dep.git else {
        return Err("dependency needs either `git` or `path`".to_string());
    };
    let target = package_cache_dir(git, dep.tag.as_deref().or(dep.branch.as_deref()));
    if target.join(".git").exists() {
        return Ok(target);
    }
    std::fs::create_dir_all(target.parent().unwrap())
        .map_err(|e| format!("cannot create package cache: {}", e))?;
    let mut command = Command::new("git");
    command.arg("clone").arg("--depth").arg("1");
    if let Some(tag) = dep.tag.as_ref().or(dep.branch.as_ref()) {
        command.arg("--branch").arg(tag);
    }
    command.arg(git).arg(&target);
    let output = command
        .output()
        .map_err(|e| format!("cannot run git: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "git clone {} failed: {}",
            git,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(target)
}

/// Resolve a dependency and, when `wang.lock` pins its commit, force the cache
/// to that exact commit. A moved tag or a stale clone must not silently change
/// what the build compiles. When `update` is set, refresh to the current
/// tag/branch tip instead of keeping the pinned revision.
pub fn resolve_dependency_locked(
    root: &Path,
    name: &str,
    dep: &Dependency,
    update: bool,
) -> Result<PathBuf, String> {
    let Some(git) = dep.git.as_ref().filter(|_| dep.path.is_none()) else {
        return resolve_dependency(root, dep);
    };
    // Reject an unusable lock before touching any Git cache or remote.
    let lock = load_lock(root)?;
    resolve_git_with_lock(root, name, dep, git, update, lock.as_ref())
}

/// Keep the exact lock validated by the checked-source loader through resolution.
pub(crate) fn resolve_dependency_with_lock(
    root: &Path, name: &str, dep: &Dependency, lock: Option<&LockFile>,
) -> Result<PathBuf, String> {
    match dep.git.as_deref().filter(|_| dep.path.is_none()) {
        Some(git) => resolve_git_with_lock(root, name, dep, git, false, lock),
        None => resolve_dependency(root, dep),
    }
}

fn resolve_git_with_lock(
    root: &Path, name: &str, dep: &Dependency, git: &str, update: bool, lock: Option<&LockFile>,
) -> Result<PathBuf, String> {
    // Validate the selected key before cloning, checking out or refreshing
    // the cache. Never let lock row order choose which revision is built.
    let pin = lock.map(|lock| lock.git_entry(name, git)).transpose()?.flatten();
    let target = resolve_dependency(root, dep)?;
    if update {
        refresh_to_tip(&target, dep.tag.as_deref().or(dep.branch.as_deref()))?;
        return Ok(target);
    }
    let Some(commit) = pin.and_then(|package| package.commit.as_deref()) else {
        return Ok(target);
    };
    ensure_commit(&target, commit)?;
    // The declared tag/branch may have moved since the lock was written.
    // Warn but keep the pinned revision; advancing requires `wang get --update`.
    let reference = dep.tag.as_deref().or(dep.branch.as_deref());
    if let Some(tip) = reference.and_then(|r| ref_tip(&target, r)) {
        if tip != commit {
            eprintln!(
                "[wang] lock: `{}` reference `{}` moved; keeping pinned commit {} (use `wang get --update` to advance)",
                name,
                reference.unwrap_or_default(),
                commit
            );
        }
    }
    Ok(target)
}

/// Fetch remote refs and detach to the current tag/branch tip (or HEAD).
/// Used by `wang get --update` to deliberately advance past a pinned commit.
fn refresh_to_tip(repo: &Path, reference: Option<&str>) -> Result<(), String> {
    if !repo.join(".git").exists() {
        return Ok(());
    }
    let fetch = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["fetch", "--tags", "origin"])
        .output()
        .map_err(|e| format!("cannot run git: {}", e))?;
    if !fetch.status.success() {
        return Err(format!(
            "cannot fetch tags in {}: {}",
            repo.display(),
            String::from_utf8_lossy(&fetch.stderr).trim()
        ));
    }
    let rev = reference.unwrap_or("HEAD");
    let checkout = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["checkout", "--detach", rev])
        .output()
        .map_err(|e| format!("cannot run git: {}", e))?;
    if !checkout.status.success() {
        return Err(format!(
            "cannot checkout {} in {}: {}",
            rev,
            repo.display(),
            String::from_utf8_lossy(&checkout.stderr).trim()
        ));
    }
    Ok(())
}

fn ref_tip(repo: &Path, reference: &str) -> Option<String> {
    if !repo.join(".git").exists() {
        return None;
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", &format!("{}^{{commit}}", reference)])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

const LOCK_VERSION: u32 = 1;

fn load_lock(root: &Path) -> Result<Option<LockFile>, String> {
    read_lock(root).map(|lock| lock.map(|(parsed, _)| parsed))
}

pub(crate) fn read_lock(root: &Path) -> Result<Option<(LockFile, String)>, String> {
    let path = root.join("wang.lock");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("cannot read dependency lock {}: {err}", path.display())),
    };
    let lock: LockFile = toml::from_str(&text)
        .map_err(|err| format!("invalid dependency lock {}: {err}", path.display()))?;
    if lock.version != LOCK_VERSION {
        return Err(format!(
            "unsupported dependency lock version {} in {}; expected {}",
            lock.version, path.display(), LOCK_VERSION,
        ));
    }
    Ok(Some((lock, text)))
}

pub(crate) fn validate_lock(root: &Path) -> Result<(), String> {
    load_lock(root).map(|_| ())
}

fn git_head(repo: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "HEAD"])
        .output()
        .map_err(|e| format!("cannot run git: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "git rev-parse failed in {}: {}",
            repo.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn ensure_commit(repo: &Path, commit: &str) -> Result<(), String> {
    if !repo.join(".git").exists() {
        return Ok(());
    }
    let head = git_head(repo)?;
    if head == commit {
        return Ok(());
    }

    let exists = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["cat-file", "-e", &format!("{}^{{commit}}", commit)])
        .status()
        .map_err(|e| format!("cannot run git: {}", e))?
        .success();
    if !exists {
        let fetch = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["fetch", "--tags", "origin"])
            .output()
            .map_err(|e| format!("cannot run git: {}", e))?;
        if !fetch.status.success() {
            return Err(format!(
                "cannot fetch pinned commit {} in {}: {}",
                commit,
                repo.display(),
                String::from_utf8_lossy(&fetch.stderr).trim()
            ));
        }
        let still_missing = !Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["cat-file", "-e", &format!("{}^{{commit}}", commit)])
            .status()
            .map_err(|e| format!("cannot run git: {}", e))?
            .success();
        if still_missing {
            // A shallow clone may not contain an older pinned commit. Unshallow
            // once, then require the exact object to exist.
            let unshallow = Command::new("git")
                .arg("-C")
                .arg(repo)
                .args(["fetch", "--unshallow", "origin"])
                .output()
                .map_err(|e| format!("cannot run git: {}", e))?;
            if !unshallow.status.success() {
                return Err(format!(
                    "cannot fetch pinned commit {} in {}: {}",
                    commit,
                    repo.display(),
                    String::from_utf8_lossy(&unshallow.stderr).trim()
                ));
            }
        }
    }

    let checkout = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["checkout", "--detach", commit])
        .output()
        .map_err(|e| format!("cannot run git: {}", e))?;
    if !checkout.status.success() {
        return Err(format!(
            "cannot checkout pinned commit {} in {}: {}",
            commit,
            repo.display(),
            String::from_utf8_lossy(&checkout.stderr).trim()
        ));
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Default)]
pub(crate) struct LockFile {
    version: u32,
    #[serde(default)]
    packages: Vec<LockPackage>,
}

#[derive(Serialize, Deserialize)]
struct LockPackage {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    git: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
}

fn ambiguous_git_pin(name: &str) -> String {
    // The Git URL may contain credentials; report the key shape, not its value.
    format!("ambiguous wang.lock entries for dependency {name}; keep one row per dependency name and Git origin")
}

impl LockFile {
    fn git_entry(&self, name: &str, git: &str) -> Result<Option<&LockPackage>, String> {
        let mut rows = self.packages.iter().filter(|row| {
            row.name == name && row.git.as_deref() == Some(git)
        });
        let first = rows.next();
        if rows.next().is_some() {
            return Err(ambiguous_git_pin(name));
        }
        Ok(first)
    }

    fn encode(&self) -> Result<String, String> {
        // This format has no parent-package namespace. Do not write a
        // transitive conflict that the very next build would reject.
        let mut keys = HashSet::new();
        for row in &self.packages {
            if let Some(git) = &row.git {
                if !keys.insert((&row.name, git)) {
                    return Err(ambiguous_git_pin(&row.name));
                }
            }
        }
        toml::to_string_pretty(self).map_err(|e| format!("cannot serialize wang.lock: {e}"))
    }
}

#[cfg(test)]
mod lock_selection;

/// Clone every dependency (recursively) and write `wang.lock` with commit
/// pins. Public tags need no registry and no authentication.
///
/// When `update` is `false` (plain `wang get`), an existing lock entry keeps
/// its pinned `commit` even if the tag has drifted; only `wang get --update`
/// refreshes revisions to the current tag/branch tip.
pub fn resolve_all(project: &Project, update: bool) -> Result<Vec<PathBuf>, String> {
    let existing = load_lock(&project.root)?;
    let mut visited = HashSet::new();
    let mut packages = Vec::new();
    let mut lock = Vec::new();
    let has_git = resolve_all_inner(
        &project.root,
        &project.manifest,
        existing.as_ref(),
        update,
        &mut visited,
        &mut packages,
        &mut lock,
    )?;
    // Preserve the existing mixed-lock record format and order, but don't
    // create, rewrite, or delete a root lock for a wholly local graph.
    if has_git && !lock.is_empty() {
        let lock_file = LockFile {
            version: LOCK_VERSION,
            packages: lock,
        };
        let text = lock_file.encode()?;
        std::fs::write(project.root.join("wang.lock"), text)
            .map_err(|e| format!("cannot write wang.lock: {}", e))?;
    }
    Ok(packages)
}

fn resolve_all_inner(
    root: &Path,
    manifest: &Manifest,
    existing_lock: Option<&LockFile>,
    update: bool,
    visited: &mut HashSet<PathBuf>,
    packages: &mut Vec<PathBuf>,
    lock: &mut Vec<LockPackage>,
) -> Result<bool, String> {
    let mut has_git = false;
    for (name, dep) in &manifest.dependencies {
        let git = dep.git.as_deref().filter(|_| dep.path.is_none());
        let existing = match (git, existing_lock) {
            (Some(git), Some(lock)) => lock.git_entry(name, git)?,
            _ => None,
        };
        let dep_root = resolve_dependency_locked(root, name, dep, update)?;
        let dep_manifest = visited.insert(dep_root.clone())
            .then(|| Manifest::load(&dep_root)).transpose()?;
        if dep.path.is_some() {
            // Path wins even if the declaration also carries Git metadata.
            // Match the loader: read a new package's manifest first, then
            // check its lock even when the local package is a leaf or alias.
            validate_lock(&dep_root)?;
        } else {
            has_git |= dep.git.is_some();
        }
        let Some(dep_manifest) = dep_manifest else { continue };
        let commit = git.and_then(|_| {
            let pinned = existing.filter(|_| !update).and_then(|row| row.commit.clone());
            pinned.or_else(|| git_head(&dep_root).ok())
        });
        lock.push(LockPackage {
            name: name.clone(),
            git: git.map(str::to_owned),
            tag: git.and_then(|_| dep.tag.clone().or_else(|| dep.branch.clone())),
            commit,
        });
        packages.push(dep_root.clone());
        has_git |= resolve_all_inner(
            &dep_root,
            &dep_manifest,
            existing_lock,
            update,
            visited,
            packages,
            lock,
        )?;
    }
    Ok(has_git)
}
