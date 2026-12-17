//! Explicit acquisition of one named Git source into an independent snapshot.
//! Ordinary dependency resolution never enters this acquisition path.
use super::{configure_named_git, is_commit_id, package_cache_dir_under, update, wang_home};
use crate::project::LocalWorkspaceRoot;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
};

mod stage;
use stage::OwnedStage;

const PRIVATE_REF: &str = "refs/wang/install-selected";
const SNAPSHOTS: &str = "installed-v1";
// The generation key already encodes source and commit. Repeating its
// 76-character selector as the checkout leaf can exceed Git for Windows'
// fixed working-directory buffer before ordinary long-path handling applies.
const CHECKOUT: &str = "repo";

#[derive(Clone)]
pub(super) struct ExactSource {
    origin: String,
    tag: Option<String>,
    branch: Option<String>,
    pub(super) commit: String,
    slot: String,
}

impl ExactSource {
    pub(super) fn new(
        origin: &str, tag: Option<&str>, branch: Option<&str>, commit: &str,
    ) -> Result<Self, String> {
        if (tag.is_none() && branch.is_none()) || !is_commit_id(commit)
            || commit.bytes().any(|byte| byte.is_ascii_uppercase())
        {
            return Err("E_GIT_INSTALL_PIN: supply a named Git selector and full lowercase commit ID".into());
        }
        let branch = branch.filter(|_| tag.is_none());
        let cache = package_cache_dir_under(Path::new(""), origin, tag, branch);
        let slot = cache.file_name().and_then(|name| name.to_str())
            .ok_or("E_GIT_INSTALL_PIN: invalid typed Git selector slot")?.to_owned();
        Ok(Self {
            origin: origin.to_owned(), tag: tag.map(str::to_owned),
            branch: branch.map(str::to_owned), commit: commit.to_owned(), slot,
        })
    }

    pub(super) fn matches(&self, origin: &str, tag: Option<&str>, branch: Option<&str>) -> bool {
        self.origin == origin && self.tag.as_deref() == tag
            && self.branch.as_deref() == branch.filter(|_| tag.is_none())
    }

    fn full_ref(&self) -> String {
        match (&self.tag, &self.branch) {
            (Some(tag), _) => format!("refs/tags/{tag}"),
            (None, Some(branch)) => format!("refs/heads/{branch}"),
            _ => unreachable!("ExactSource requires a named selector"),
        }
    }

    fn generation(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"wang-git-generation-v1\0");
        hasher.update(self.slot.as_bytes());
        hasher.update(self.commit.as_bytes());
        hex::encode(hasher.finalize())
    }

    pub(super) fn lookup(&self, name: &str) -> Result<Option<PathBuf>, String> {
        let pkg = LocalWorkspaceRoot::open(&wang_home().join("pkg"))
            .map_err(|_| "E_GIT_INSTALL_PATH: invalid configured Git cache")?;
        self.lookup_under(&pkg, name, None)
    }

    fn lookup_under(
        &self, pkg: &LocalWorkspaceRoot, name: &str, acquired_raw: Option<&str>,
    ) -> Result<Option<PathBuf>, String> {
        let Some(namespace) = optional_child(pkg, SNAPSHOTS)? else { return Ok(None) };
        let Some(generation) = optional_child(&namespace, &self.generation())? else { return Ok(None) };
        let repo = generation.admit_dir(&generation.path().join(CHECKOUT))
            .map_err(|_| "E_GIT_INSTALL_PATH: incomplete or redirected installed Git snapshot")?;
        self.verify_checkout(repo.as_path(), name, acquired_raw).map(Some)
    }

    fn verify_checkout(&self, repo: &Path, name: &str, acquired_raw: Option<&str>) -> Result<PathBuf, String> {
        require_git_cwd(repo)?;
        let canonical = update::installed_named_slot(repo, name)?;
        if canonical != repo
            || update::admitted_named_tip_for_slot(repo, name, &self.origin, Some(&self.slot))? != self.commit
        {
            return Err("E_GIT_INSTALL_PIN: installed snapshot has a different origin, selector or commit".into());
        }
        let full_ref = self.full_ref();
        if read_git(repo, &["config", "--local", "--no-includes", "--get-all", "wang.install-full-ref"])? != full_ref {
            return Err("E_GIT_INSTALL_PIN: installed snapshot was not acquired from the exact named ref".into());
        }
        let raw = self.verify_selected_ref(repo)?;
        if read_git(repo, &["config", "--local", "--no-includes", "--get-all", "wang.install-raw-ref"])? != raw {
            return Err("E_GIT_INSTALL_PIN: installed snapshot raw ref object changed".into());
        }
        // Annotated tags can peel to the same commit after replacement.
        // A fresh acquisition cannot adopt a different raw ref object.
        if acquired_raw.is_some_and(|expected| expected != raw.as_str()) {
            return Err("E_GIT_INSTALL_PIN: snapshot raw ref object differs from this acquisition".into());
        }
        Ok(canonical)
    }

    fn verify_selected_ref(&self, repo: &Path) -> Result<String, String> {
        let raw = read_git(repo, &["rev-parse", "--verify", PRIVATE_REF])?;
        if raw.len() != self.commit.len() || !is_commit_id(&raw) {
            return Err("E_GIT_INSTALL_PIN: selected Git ref is not a full object ID".into());
        }
        let kind = read_git(repo, &["cat-file", "-t", &raw])?;
        if kind != "commit" && !(self.tag.is_some() && kind == "tag") {
            return Err("E_GIT_INSTALL_PIN: selected Git ref does not name the required object kind".into());
        }
        let peeled = format!("{PRIVATE_REF}^{{commit}}");
        if read_git(repo, &["rev-parse", "--verify", &peeled])? != self.commit {
            return Err("E_GIT_INSTALL_PIN: exact named Git ref does not match the requested commit".into());
        }
        Ok(raw)
    }

    fn acquisition_protocol(&self) -> Result<&'static str, String> {
        let policy = std::env::var_os("GIT_ALLOW_PROTOCOL");
        let allowed = |protocol: &str| {
            policy.as_deref().and_then(|value| value.to_str())
                .is_some_and(|value| value.split(':').any(|entry| entry == protocol))
        };
        if let Some(url) = self.origin.strip_prefix("https://") {
            let (host, path) = url.split_once('/').ok_or("E_GIT_INSTALL_ORIGIN: invalid HTTPS Git origin")?;
            if host.is_empty() || !host.bytes().all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte))
                || path.split('/').any(|segment| segment.is_empty() || segment == "." || segment == ".."
                    || !segment.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte)))
                || (policy.is_some() && !allowed("https"))
            {
                return Err("E_GIT_INSTALL_ORIGIN: HTTPS Git origin is not admitted by the transport policy".into());
            }
            return Ok("https");
        }
        if let Some(file) = self.origin.strip_prefix("file:///").filter(|_| allowed("file")) {
            let path = exact_local_url_path(file)?;
            LocalWorkspaceRoot::open(&path)
                .map_err(|_| "E_GIT_INSTALL_ORIGIN: local Git source path is redirected or not an ordinary directory")?;
            return Ok("file");
        }
        Err("E_GIT_INSTALL_ORIGIN: use an admitted HTTPS origin or explicitly allow a local file Git source".into())
    }
}

fn exact_local_url_path(encoded: &str) -> Result<PathBuf, String> {
    let invalid = || "E_GIT_INSTALL_ORIGIN: file Git source requires an exact local absolute path";
    let mut decoded = Vec::with_capacity(encoded.len());
    let mut bytes = encoded.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let hi = bytes.next().and_then(|byte| char::from(byte).to_digit(16)).ok_or_else(invalid)?;
            let lo = bytes.next().and_then(|byte| char::from(byte).to_digit(16)).ok_or_else(invalid)?;
            let decoded_byte = (hi * 16 + lo) as u8;
            if matches!(decoded_byte, b'/' | b'\\' | b':' | 0) {
                return Err(invalid().into());
            }
            decoded.push(decoded_byte);
        } else {
            if matches!(byte, b'\\' | b'?' | b'#') {
                return Err(invalid().into());
            }
            decoded.push(byte);
        }
    }
    let decoded = String::from_utf8(decoded).map_err(|_| invalid())?;
    if decoded.chars().any(char::is_control)
        || decoded.split('/').any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(invalid().into());
    }
    #[cfg(windows)]
    let result = {
        let first = decoded.as_bytes();
        if first.len() < 4 || !first[0].is_ascii_alphabetic() || first[1] != b':' || first[2] != b'/' {
            return Err(invalid().into());
        }
        PathBuf::from(decoded)
    };
    #[cfg(not(windows))]
    let result = Path::new("/").join(decoded);
    Ok(result)
}

fn read_git(repo: &Path, args: &[&str]) -> Result<String, String> {
    let bytes = update::named_read(repo, args)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "E_GIT_INSTALL_PIN: invalid local Git identity output")?;
    let mut rows = text.lines();
    let row = rows.next().filter(|row| !row.is_empty())
        .ok_or("E_GIT_INSTALL_PIN: missing local Git identity output")?;
    if rows.next().is_some() {
        return Err("E_GIT_INSTALL_PIN: ambiguous local Git identity output".into());
    }
    Ok(row.to_owned())
}

fn ordinary_child(parent: &LocalWorkspaceRoot, name: &str) -> Result<PathBuf, String> {
    parent.admit_direct_child(Path::new(name))
        .map_err(|_| "E_GIT_INSTALL_PATH: redirected Git install path".into())
}

fn optional_child(parent: &LocalWorkspaceRoot, name: &str) -> Result<Option<LocalWorkspaceRoot>, String> {
    let path = ordinary_child(parent, name)?;
    match fs::symlink_metadata(&path) {
        Ok(_) => {
            let child = LocalWorkspaceRoot::open(&path)
                .map_err(|_| "E_GIT_INSTALL_PATH: redirected Git install directory")?;
            if child.path() != path.as_path() {
                return Err("E_GIT_INSTALL_PATH: Git install directory is not exact".into());
            }
            Ok(Some(child))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err("E_GIT_INSTALL_PATH: cannot inspect Git install directory".into()),
    }
}

fn shared_child(parent: &LocalWorkspaceRoot, name: &str) -> Result<LocalWorkspaceRoot, String> {
    if let Some(existing) = optional_child(parent, name)? {
        return Ok(existing);
    }
    let path = ordinary_child(parent, name)?;
    match fs::create_dir(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
        Err(_) => return Err("E_GIT_INSTALL_PATH: cannot create Git cache directory".into()),
    }
    optional_child(parent, name)?.ok_or_else(|| "E_GIT_INSTALL_PATH: Git cache directory disappeared".into())
}

pub(super) fn require_stage_platform() -> Result<(), String> {
    if cfg!(windows) {
        Ok(())
    } else {
        Err("E_GIT_INSTALL_SCOPE: exact Git first install is currently supported only on Windows".into())
    }
}

pub(super) fn bootstrap_cache(app: &Path) -> Result<LocalWorkspaceRoot, String> {
    let app = LocalWorkspaceRoot::open(app)
        .map_err(|_| "E_GIT_INSTALL_PATH: invalid application directory")?;
    let home = wang_home();
    let absolute = if home.is_absolute() {
        home
    } else {
        std::env::current_dir().map_err(|_| "E_GIT_INSTALL_PATH: missing working directory")?.join(home)
    };
    let parent = LocalWorkspaceRoot::open(absolute.parent()
        .ok_or("E_GIT_INSTALL_PATH: invalid Wang home parent")?)
        .map_err(|_| "E_GIT_INSTALL_PATH: Wang home parent is redirected or absent")?;
    let leaf = absolute.file_name().and_then(|leaf| leaf.to_str())
        .ok_or("E_GIT_INSTALL_PATH: invalid Wang home directory")?;
    let pkg = ordinary_child(&parent, leaf)?.join("pkg");
    if app.path().starts_with(&pkg) || pkg.starts_with(app.path()) {
        return Err("E_GIT_INSTALL_PATH: application source root overlaps the configured Git cache".into());
    }
    let home = shared_child(&parent, leaf)?;
    shared_child(&home, "pkg")
}

pub(super) struct PreparedSource {
    pub(super) source: ExactSource,
    pub(super) repo: PathBuf,
    pkg: LocalWorkspaceRoot,
    stage: Option<(OwnedStage, String)>,
}

impl PreparedSource {
    pub(super) fn prepare(pkg: LocalWorkspaceRoot, source: ExactSource, name: &str) -> Result<Self, String> {
        if let Some(repo) = source.lookup_under(&pkg, name, None)? {
            return Ok(Self { source, repo, pkg, stage: None });
        }
        // Refuse an unusable destination before contacting the source.
        require_git_cwd(&pkg.path().join(SNAPSHOTS).join(source.generation()).join(CHECKOUT))?;
        let protocol = source.acquisition_protocol()?;
        let mut stage = OwnedStage::open(&pkg)?;
        let generation = stage.reserve_generation()?;
        let repo = stage.reserve_repo(&generation, CHECKOUT)?;
        require_git_cwd(&repo)?;
        let format = if source.commit.len() == 40 { "--object-format=sha1" } else { "--object-format=sha256" };
        invoke_git(&repo, protocol, false, &["init", "--quiet", "--template=", format],
            "initialize the owned repository")?;
        invoke_git(&repo, protocol, true, &["config", "--local", "--add", "remote.origin.url", &source.origin],
            "bind the origin")?;
        let full = source.full_ref();
        invoke_git(&repo, protocol, false, &["check-ref-format", &full], "validate the named Git ref")?;
        let refspec = format!("{full}:{PRIVATE_REF}");
        invoke_git(&repo, protocol, true,
            &["fetch", "--quiet", "--depth=1", "--no-tags", "--no-recurse-submodules",
                "--no-write-fetch-head", "--refmap=", "origin", &refspec],
            "fetch the one selected Git ref")?;
        let raw = source.verify_selected_ref(&repo)?;
        invoke_git(&repo, protocol, true,
            &["checkout", "--quiet", "--no-recurse-submodules", "--detach", &source.commit],
            "materialize the exact detached commit")?;
        let stamp = format!("{}:{}", source.slot, source.commit);
        for (key, value) in [
            ("wang.selector-tip", stamp.as_str()),
            ("wang.install-full-ref", full.as_str()),
            ("wang.install-raw-ref", raw.as_str()),
        ] {
            invoke_git(&repo, protocol, true, &["config", "--local", "--add", key, value],
                "record the exact Git source identity")?;
        }
        let repo = source.verify_checkout(&repo, name, Some(&raw))?;
        Ok(Self { source, repo, pkg, stage: Some((stage, raw)) })
    }

    pub(super) fn publish(&self, name: &str) -> Result<(PathBuf, bool), String> {
        let Some((stage, acquired_raw)) = self.stage.as_ref() else {
            return self.source.verify_checkout(&self.repo, name, None).map(|repo| (repo, false));
        };
        let acquired_raw = Some(acquired_raw.as_str());
        self.source.verify_checkout(&self.repo, name, acquired_raw)?;
        let namespace = shared_child(&self.pkg, SNAPSHOTS)?;
        let target = ordinary_child(&namespace, &self.source.generation())?;
        match stage.publish_generation(&target)? {
            true => self.source.verify_checkout(&target.join(CHECKOUT), name, acquired_raw)
                .map(|repo| (repo, false)),
            false => {
                // A competitor can only win with a complete no-replace
                // publication. Its worktree is separately graph-verified.
                self.source.lookup_under(&self.pkg, name, acquired_raw)?
                    .map(|repo| (repo, true))
                    .ok_or_else(|| "E_GIT_INSTALL_PATH: cannot publish the owned Git snapshot".into())
            }
        }
    }
}

#[cfg(windows)]
fn require_git_cwd(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let width = |value: &Path| value.as_os_str().encode_wide().count();
    let admin = path.join(".git");
    // Conservatively count the verbatim prefix. Git's startup has fixed-size
    // cwd/config buffers and an early directory limit, independently of the
    // long-path option used by later repository file operations.
    if width(path) >= 260 || width(&admin) >= 248 || width(&admin.join("config.lock")) >= 260 {
        return Err("E_GIT_INSTALL_PATH: checkout path is too long for Git for Windows; use a shorter WANG_HOME".into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn require_git_cwd(_path: &Path) -> Result<(), String> { Ok(()) }

fn invoke_git(
    repo: &Path, protocol: &str, bind: bool, args: &[&str], step: &str,
) -> Result<(), String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(repo);
    configure_named_git(&mut command);
    command.env("GIT_ALLOW_PROTOCOL", protocol)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .env_remove("GIT_SSL_NO_VERIFY")
        .args(["-c", "http.followRedirects=false", "-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=15"]);
    if bind {
        command.args(["--git-dir=.git", "--work-tree=."]);
    }
    let result = command.args(args).output()
        .map_err(|_| format!("E_GIT_INSTALL_ACQUIRE: cannot run Git to {step}"))?;
    if result.status.success() {
        Ok(())
    } else {
        // External diagnostics may contain paths or credentials.
        Err(format!("E_GIT_INSTALL_ACQUIRE: Git could not {step}"))
    }
}
