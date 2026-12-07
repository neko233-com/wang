use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

fn default_version() -> String {
    "0.1.0".to_string()
}

fn default_entry() -> String {
    "src/main.wang".to_string()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PackageInfo {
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

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Manifest {
    pub package: PackageInfo,
    #[serde(default)]
    pub dependencies: BTreeMap<String, Dependency>,
}

impl Manifest {
    pub fn load(root: &Path) -> Result<Manifest, String> {
        let path = root.join("wang.toml");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
        toml::from_str(&text).map_err(|e| format!("invalid {}: {}", path.display(), e))
    }

    pub fn synthetic(name: &str, entry: &str) -> Manifest {
        Manifest {
            package: PackageInfo {
                name: name.to_string(),
                version: "0.1.0".to_string(),
                entry: entry.to_string(),
                description: String::new(),
                authors: Vec::new(),
            },
            dependencies: BTreeMap::new(),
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

impl Project {
    pub fn discover(path: &Path) -> Result<Project, String> {
        let path = if path.as_os_str().is_empty() {
            Path::new(".")
        } else {
            path
        };
        let metadata = std::fs::metadata(path)
            .map_err(|e| format!("cannot open {}: {}", path.display(), e))?;
        if metadata.is_file() {
            let root = path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));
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
            let mut manifest = Manifest::synthetic(&name, &file_name);
            manifest.package.entry = file_name;
            return Ok(Project {
                root,
                entry: path.to_path_buf(),
                manifest,
                single_file: true,
            });
        }
        let root = path.to_path_buf();
        let manifest_path = root.join("wang.toml");
        let manifest = if manifest_path.exists() {
            Manifest::load(&root)?
        } else {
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

    pub fn name(&self) -> &str {
        &self.manifest.package.name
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
/// what the build compiles.
pub fn resolve_dependency_locked(
    root: &Path,
    name: &str,
    dep: &Dependency,
) -> Result<PathBuf, String> {
    let target = resolve_dependency(root, dep)?;
    let Some(git) = &dep.git else {
        return Ok(target);
    };
    let Some(lock) = load_lock(root) else {
        return Ok(target);
    };
    let Some(commit) = lock
        .packages
        .iter()
        .find(|package| package.name == name && package.git.as_deref() == Some(git.as_str()))
        .and_then(|package| package.commit.clone())
    else {
        return Ok(target);
    };
    ensure_commit(&target, &commit)?;
    Ok(target)
}

fn load_lock(root: &Path) -> Option<LockFile> {
    let text = std::fs::read_to_string(root.join("wang.lock")).ok()?;
    toml::from_str(&text).ok()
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
struct LockFile {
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

/// Clone every dependency (recursively) and write `wang.lock` with commit
/// pins. Public tags need no registry and no authentication.
pub fn resolve_all(project: &Project) -> Result<Vec<PathBuf>, String> {
    let mut visited = HashSet::new();
    let mut packages = Vec::new();
    let mut lock = Vec::new();
    resolve_all_inner(
        &project.root,
        &project.manifest,
        &mut visited,
        &mut packages,
        &mut lock,
    )?;
    if !lock.is_empty() {
        let lock_file = LockFile {
            version: 1,
            packages: lock,
        };
        let text = toml::to_string_pretty(&lock_file)
            .map_err(|e| format!("cannot serialize wang.lock: {}", e))?;
        std::fs::write(project.root.join("wang.lock"), text)
            .map_err(|e| format!("cannot write wang.lock: {}", e))?;
    }
    Ok(packages)
}

fn resolve_all_inner(
    root: &Path,
    manifest: &Manifest,
    visited: &mut HashSet<PathBuf>,
    packages: &mut Vec<PathBuf>,
    lock: &mut Vec<LockPackage>,
) -> Result<(), String> {
    for (name, dep) in &manifest.dependencies {
        let dep_root = resolve_dependency_locked(root, name, dep)?;
        if !visited.insert(dep_root.clone()) {
            continue;
        }
        let dep_manifest = Manifest::load(&dep_root)?;
        let commit = if dep.git.is_some() {
            Command::new("git")
                .arg("-C")
                .arg(&dep_root)
                .args(["rev-parse", "HEAD"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        } else {
            None
        };
        lock.push(LockPackage {
            name: name.clone(),
            git: dep.git.clone(),
            tag: dep.tag.clone().or_else(|| dep.branch.clone()),
            commit,
        });
        packages.push(dep_root.clone());
        resolve_all_inner(&dep_root, &dep_manifest, visited, packages, lock)?;
    }
    Ok(())
}
