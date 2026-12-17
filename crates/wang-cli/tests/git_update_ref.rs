//! Actual CLI, private local Git origin. Run the whole test in a suspended-
//! before-entry job; fixture_process also gives each child a deadline.
#![cfg(all(target_os = "windows", target_arch = "x86_64"))]

#[path = "support/fixture_process.rs"]
mod fixture_process;
#[allow(dead_code)]
mod support;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Fixture {
    root: PathBuf,
    origin: PathBuf,
    url: String,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Only our exclusively created tree (including its disposable clones).
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Fixture {
    fn new() -> Self {
        let root = support::exclusive_temp_dir("git-update");
        let origin = root.join("origin");
        fs::create_dir(&origin).unwrap();
        fs::write(root.join("empty.gitconfig"), "").unwrap();
        let path = origin.to_str().unwrap().replace('\\', "/");
        let path = path.strip_prefix("//?/").unwrap_or(&path);
        let url = format!("file:///{}", path.replace('%', "%25").replace(' ', "%20")
            .replace('#', "%23").replace('\'', "%27"));
        let f = Self { root, origin, url };
        f.git(&f.origin, &["init", "-q", "--initial-branch=main", "--template="]);
        fs::write(f.origin.join("wang.toml"),
            "[package]\nname='library'\nentry='lib.wang'\n").unwrap();
        f
    }

    fn command(&self, exe: &str) -> Command {
        let mut cmd = Command::new(exe);
        cmd.current_dir(&self.root)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_ALLOW_PROTOCOL", "file")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.root.join("empty.gitconfig"))
            .env("GIT_CONFIG_COUNT", "0")
            .env("GIT_AUTHOR_NAME", "fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
            .env("GIT_COMMITTER_NAME", "fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid");
        for key in [
            "GIT_CONFIG_PARAMETERS", "GIT_TEMPLATE_DIR", "GIT_DIR", "GIT_COMMON_DIR",
            "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY",
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        ] {
            cmd.env_remove(key);
        }
        cmd
    }

    fn git(&self, repo: &Path, args: &[&str]) -> String {
        let output = fixture_process::run(self.command("git")
            .args(["-c", "core.longpaths=true"]).arg("-C").arg(repo).args(args));
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    fn commit(&self, value: i64) -> String {
        fs::write(self.origin.join("lib.wang"),
            format!("pub fn answer() -> int {{ return {value}; }}\n")).unwrap();
        self.git(&self.origin, &["add", "wang.toml", "lib.wang"]);
        self.git(&self.origin, &["commit", "-qm", &value.to_string()]);
        self.git(&self.origin, &["rev-parse", "HEAD"])
    }

    fn project(&self, label: &str, extra: &str) -> PathBuf {
        let project = self.root.join(label);
        fs::create_dir(&project).unwrap();
        let manifest = format!(
            "[package]\nname='app'\nentry='main.wang'\n[dependencies]\nlib={{git='{}'{extra}}}\n",
            self.url,
        );
        fs::write(project.join("wang.toml"), manifest).unwrap();
        fs::write(project.join("main.wang"),
            "import lib;\nfn main() { Io.Println(lib.answer()); }\n").unwrap();
        project
    }

    fn cli(&self, project: &Path, home: &str, command: &str, update: bool) -> Output {
        let mut cmd = self.command(env!("CARGO_BIN_EXE_wang"));
        cmd.env("WANG_HOME", self.root.join(home)).arg(command).arg(project);
        if update {
            cmd.arg("--update");
        } else {
            // Ordinary get and actual source consumption must work offline.
            cmd.env("GIT_ALLOW_PROTOCOL", "none");
        }
        fixture_process::run(&mut cmd)
    }

    fn assert_cache_path(&self, cache: &Path, home: &str) {
        // Wang can report the validated checkout using Windows' verbatim
        // prefix. Compare real existing paths, not their lexical spellings.
        assert!(cache.is_absolute());
        let cache = fs::canonicalize(cache).unwrap();
        let pkg = fs::canonicalize(self.root.join(home).join("pkg")).unwrap();
        assert_eq!(cache.parent(), Some(pkg.as_path()), "cache escaped the owned package root");
    }

    fn get(&self, project: &Path, home: &str, update: bool, hash: &str, value: i64) -> Vec<u8> {
        let output = self.cli(project, home, "get", update);
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("resolved 1 package(s)"));
        let cache = Path::new(lines.next().unwrap().trim());
        self.assert_cache_path(cache, home);
        assert_eq!(self.git(cache, &["rev-parse", "HEAD"]), hash);
        assert_eq!(self.git(cache, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");

        let lock = fs::read(project.join("wang.lock")).unwrap();
        let file: toml::Value = toml::from_str(std::str::from_utf8(&lock).unwrap()).unwrap();
        let rows = file["packages"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["git"].as_str(), Some(self.url.as_str()));
        assert_eq!(rows[0]["commit"].as_str(), Some(hash));
        let run = self.cli(project, home, "run", false);
        assert!(run.status.success(), "{run:?}");
        assert_eq!(run.stdout, format!("{value}\n").as_bytes());
        lock
    }

    fn reject(&self, project: &Path, home: &str, message: &str) {
        let lock = project.join("wang.lock");
        let before = fs::read(&lock).unwrap();
        let output = self.cli(project, home, "get", true);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains(message), "{output:?}");
        assert_eq!(fs::read(&lock).unwrap(), before);
    }
}

#[test]
fn explicit_git_update_uses_the_selected_remote_commit_only() {
    let f = Fixture::new();
    let a = f.commit(11);
    f.git(&f.origin, &["branch", "gameplay"]);
    f.git(&f.origin, &["tag", "-a", "gameplay", "-m", "first"]);
    let branch = f.project("branch", ",branch='gameplay'");
    let default = f.project("default", "");
    let tag = f.project("tag", ",tag='gameplay',branch='main'");
    let branch_a = f.get(&branch, "warm", true, &a, 11);
    let head_a = f.get(&default, "default-home", true, &a, 11);
    let tag_a = f.get(&tag, "warm", true, &a, 11);

    // A stale local branch, an annotated tag with the same short name,
    // and the remote default now point at three different commits.
    let b = f.commit(22);
    f.git(&f.origin, &["update-ref", "refs/heads/gameplay", &b, &a]);
    let c = f.commit(33);
    assert_eq!(f.get(&branch, "warm", false, &a, 11), branch_a);
    assert_eq!(f.get(&default, "default-home", false, &a, 11), head_a);
    let branch_b = f.get(&branch, "warm", true, &b, 22);
    fs::write(branch.join("wang.lock"), &branch_a).unwrap();
    assert_eq!(f.get(&branch, "cold", true, &b, 22), branch_b);
    assert_eq!(f.get(&branch, "warm", false, &b, 22), branch_b);
    f.get(&default, "default-home", true, &c, 33);
    assert_eq!(f.get(&tag, "warm", true, &a, 11), tag_a);
    assert_eq!(f.get(&tag, "tag-cold", true, &a, 11), tag_a);

    // Deleting the branch leaves a valid same-name tag and prior FETCH_HEAD.
    f.git(&f.origin, &["branch", "-d", "gameplay"]);
    f.reject(&branch, "warm", "cannot fetch the requested Git reference");
    assert_eq!(f.get(&branch, "warm", false, &b, 22), branch_b);

    // A newly cloned cache must not authorize silently retargeting a locked tag.
    f.git(&f.origin, &["tag", "-d", "gameplay"]);
    f.git(&f.origin, &["tag", "-a", "gameplay", "-m", "moved"]);
    f.reject(&tag, "warm", "locked Git tag changed");
    f.reject(&tag, "tag-fresh", "locked Git tag changed");
    assert_eq!(f.get(&tag, "warm", false, &a, 11), tag_a);

    f.git(&f.origin, &["tag", "next"]);
    let next = f.project("new-tag", ",tag='next'");
    fs::write(next.join("wang.lock"), &tag_a).unwrap();
    f.get(&next, "tag-home", true, &c, 33);

    let invalid = f.project("invalid", ",branch='bad..ref'");
    fs::write(invalid.join("wang.lock"), b"# preserve\r\nversion = 1\r\n").unwrap();
    f.reject(&invalid, "never-created", "invalid Git reference");
    assert!(!f.root.join("never-created").exists());
}

impl Fixture {
    fn parent(&self, name: &str, alias: &str) -> PathBuf {
        let dir = self.root.join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("wang.toml"), format!(
            "[package]\nname='{name}'\nentry='lib.wang'\n[dependencies]\n{alias}={{git='{}',branch='main'}}\n",
            self.url,
        )).unwrap();
        fs::write(dir.join("lib.wang"), format!(
            "import {alias};\npub fn read() -> int {{ return {alias}.answer(); }}\n"
        )).unwrap();
        dir
    }

    fn diamond(&self, name: &str, left: &str, right: &str) -> PathBuf {
        let dir = self.root.join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("wang.toml"), format!(
            "[package]\nname='{name}'\nentry='main.wang'\n[dependencies]\nleftlib={{path='../{left}'}}\nrightlib={{path='../{right}'}}\n"
        )).unwrap();
        fs::write(dir.join("main.wang"), concat!(
            "import leftlib;\nimport rightlib;\n",
            "fn main() { Io.Println(leftlib.read() + rightlib.read()); }\n"
        )).unwrap();
        dir
    }

    fn resolve_graph(
        &self, app: &Path, update: bool, commit: &str, aliases: &[&str],
    ) -> PathBuf {
        let result = self.cli(app, "shared", "get", update);
        assert!(result.status.success(), "{result:?}");
        let text = String::from_utf8(result.stdout).unwrap();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("resolved 3 package(s)"));
        let paths: Vec<_> = lines.map(|line| PathBuf::from(line.trim())).collect();
        assert_eq!(paths.len(), 3);
        let cache = &paths[1]; // left path, shared Git leaf, right path
        self.assert_cache_path(cache, "shared");
        assert_eq!(self.git(cache, &["rev-parse", "HEAD"]), commit);

        let doc: toml::Value = fs::read_to_string(app.join("wang.lock")).unwrap().parse().unwrap();
        let rows = doc["packages"].as_array().unwrap();
        assert_eq!(rows.len(), 2 + aliases.len());
        let names: Vec<_> = rows.iter().filter(|r| r.get("git").is_some()).map(|row| {
            assert_eq!(row["git"].as_str(), Some(self.url.as_str()));
            assert_eq!(row["tag"].as_str(), Some("main"));
            assert_eq!(row["selector"].as_str(), Some("branch"));
            assert_eq!(row["commit"].as_str(), Some(commit));
            row["name"].as_str().unwrap()
        }).collect();
        assert_eq!(names.as_slice(), aliases);
        cache.clone()
    }

    fn run_graph(&self, app: &Path, expected: &[u8]) {
        let output = self.cli(app, "shared", "run", false);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stdout, expected);
    }

    fn conflict(&self, app: &Path, command: &str, update: bool) {
        eprintln!("checking conflict: {command} update={update} app={:?}", app.file_name());
        let output = self.cli(app, "shared", command, update);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr)
            .contains("conflicting wang.lock pins for dependency lib"), "{output:?}");
    }
}

#[test]
fn transitive_pins_bind_the_checkout_and_the_published_graph() {
    let f = Fixture::new();
    let a = f.commit(11);
    let peer = f.project("peer", ",branch='main'");
    let left = f.parent("first", "lib");
    let right = f.parent("second", "lib");
    let app = f.diamond("consumer", "first", "second");
    let lock = |dir: &Path| fs::read(dir.join("wang.lock")).unwrap();
    let cache = f.resolve_graph(&app, true, &a, &["lib"]);
    let app_a = lock(&app);
    let pin_a = f.get(&peer, "shared", false, &a, 11);
    assert!(!left.join("wang.lock").exists() && !right.join("wang.lock").exists());

    // The peer updates the shared cache normally. Reintroduce that drift
    // independently before each ordinary command without changing app_a.
    let b = f.commit(22);
    let pin_b = f.get(&peer, "shared", true, &b, 22);
    f.run_graph(&app, b"22\n");
    assert_eq!(f.git(&cache, &["rev-parse", "HEAD"]), a);
    // A stale unrelated row is not a selected pin. Missing and short
    // commits on the selected key must fail before creating this cache.
    let incomplete = format!("version = 1\n[[packages]]\nname='lib'\ngit='{}'\n", f.url);
    for suffix in ["", "commit='1234567'\n"] {
        let invalid = format!("{incomplete}{suffix}");
        fs::write(right.join("wang.lock"), &invalid).unwrap();
        let result = f.cli(&right, "unused", "get", true);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("invalid wang.lock commit"));
        assert_eq!(lock(&right), invalid.as_bytes());
        assert!(!f.root.join("unused").exists());
        let ordinary = f.cli(&app, "shared", "get", false);
        assert_eq!(ordinary.status.code(), Some(1), "{ordinary:?}");
        assert!(String::from_utf8_lossy(&ordinary.stderr).contains("invalid wang.lock commit"));
        assert_eq!(lock(&app), app_a);
    }
    let unrelated = incomplete.replace("name='lib'", "name='retired'");
    fs::write(right.join("wang.lock"), &unrelated).unwrap();
    f.get(&peer, "shared", false, &b, 22);
    let check = f.cli(&app, "shared", "check", false);
    assert!(check.status.success(), "{check:?}");
    assert_eq!(f.git(&cache, &["rev-parse", "HEAD"]), a);
    f.get(&peer, "shared", false, &b, 22);
    f.resolve_graph(&app, false, &a, &["lib"]);
    assert_eq!(lock(&app), app_a);
    assert_eq!(lock(&right), unrelated.as_bytes());

    // A coherent A remains readable. Updating only the app must not
    // override the independently pinned parent while the new tip is B.
    fs::write(left.join("wang.lock"), &pin_a).unwrap();
    f.run_graph(&app, b"22\n");
    f.reject(&app, "shared", "fetched Git commit disagrees with declaring package lock");
    assert_eq!(lock(&left), pin_a);
    assert_eq!(f.git(&cache, &["rev-parse", "HEAD"]), a);

    // Both maintainers independently opt into B before the application.
    // No sibling can legally reselect A while collecting diagnostics.
    // This tests refusal before access, not rollback of the whole cache.
    for parent in [&left, &right] {
        let updated = f.cli(parent, "shared", "get", true);
        assert!(updated.status.success(), "{parent:?}: {updated:?}");
        assert_eq!(lock(parent), pin_b);
    }
    for command in ["get", "check", "run"] {
        f.conflict(&app, command, false);
        assert_eq!(lock(&app), app_a, "{command}: application lock");
        assert_eq!(lock(&left), pin_b, "{command}: first lock");
        assert_eq!(lock(&right), pin_b, "{command}: second lock");
        assert_eq!(f.git(&cache, &["rev-parse", "HEAD"]), b, "{command}: conflict");
    }
    f.resolve_graph(&app, true, &b, &["lib"]);
    f.run_graph(&app, b"44\n");
    let app_b = lock(&app);

    // No application pin yet: the second parent cannot move the same
    // checkout after the first has been read, even during update.
    let fresh = f.diamond("fresh", "first", "second");
    fs::write(right.join("wang.lock"), &pin_a).unwrap();
    fs::write(peer.join("wang.lock"), &pin_a).unwrap();
    // Start on A: a failed plain get must still have honored the first
    // parent's B before rejecting its sibling, not merely kept stale A.
    f.get(&peer, "shared", false, &a, 11);
    for (command, update) in [("get", false), ("get", true), ("run", false)] {
        f.conflict(&fresh, command, update);
        assert!(!fresh.join("wang.lock").exists(), "{command} update={update}");
        assert_eq!(lock(&left), pin_b, "{command} update={update}: first lock");
        assert_eq!(lock(&right), pin_a, "{command} update={update}: second lock");
        assert_eq!(f.git(&cache, &["rev-parse", "HEAD"]), b, "{command} update={update}");
    }
    assert!(f.cli(&right, "shared", "get", true).status.success());
    f.resolve_graph(&fresh, false, &b, &["lib"]);
    assert_eq!(lock(&fresh), app_b);
    f.run_graph(&fresh, b"44\n");

    // A second name for the same checkout needs its own root lock row.
    let third = f.parent("third", "lib");
    let fourth = f.parent("fourth", "another");
    let aliases = f.diamond("aliases", "third", "fourth");
    f.resolve_graph(&aliases, false, &b, &["lib", "another"]);
    f.run_graph(&aliases, b"44\n");

    // An otherwise ordinary future package version has a newer lock
    // format. Reject before publication; ordinary reuse still selects B.
    fs::write(f.origin.join("wang.lock"), b"version = 3\n").unwrap();
    f.git(&f.origin, &["add", "wang.lock"]);
    let c = f.commit(33);
    f.reject(&aliases, "shared", "unsupported dependency lock version 3");
    assert!(!third.join("wang.lock").exists() && !fourth.join("wang.lock").exists());
    f.run_graph(&aliases, b"44\n");
    assert_eq!(f.git(&cache, &["rev-parse", "HEAD"]), b);
    eprintln!("local-only diamond A={a} B={b} incompatible leaf={c}; restored B");
}

#[test]
fn typed_cache_acquisition_refuses_missing_wrong_origin_and_unadmitted_head() {
    let f = Fixture::new();
    let commit = f.commit(41);
    let project = f.project("first-get", ",branch='main'");
    let home = f.root.join("guarded-home");
    let slot = wang_core::manifest::package_cache_dir_under(&home, &f.url, None, Some("main"));
    let missing = f.cli(&project, "guarded-home", "get", false);
    assert_eq!(missing.status.code(), Some(1), "{missing:?}");
    assert!(missing.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("missing typed Git cache"));
    assert!(!home.exists() && !project.join("wang.lock").exists());

    fs::create_dir_all(&slot).unwrap();
    f.git(&slot, &["init", "-q", "--initial-branch=main", "--template="]);
    f.git(&slot, &["remote", "add", "origin", "file:///not-the-declared-origin"]);
    let previous = b"version = 2\n";
    fs::write(project.join("wang.lock"), previous).unwrap();
    f.reject(&project, "guarded-home", "typed Git cache origin does not match");
    assert_eq!(fs::read(project.join("wang.lock")).unwrap(), previous);
    assert!(!slot.join(".git/FETCH_HEAD").exists());
    let config = fs::read_to_string(slot.join(".git/config")).unwrap();
    assert!(!config.contains("selector-tip"));

    f.get(&project, "warm-guard", true, &commit, 41);
    let warm = wang_core::manifest::package_cache_dir_under(
        &f.root.join("warm-guard"), &f.url, None, Some("main"),
    );
    let stamp = f.git(&warm, &["config", "--local", "--get", "wang.selector-tip"]);
    f.git(&warm, &["config", "--local", "wang.selector-tip", &format!("selector-v2-{}:{commit}", "0".repeat(64))]);
    let misplaced = f.project("warm-misplaced", ",branch='main'");
    let invalid = f.cli(&misplaced, "warm-guard", "get", false);
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("no admitted Git tip"));
    assert!(!misplaced.join("wang.lock").exists());
    f.git(&warm, &["config", "--local", "wang.selector-tip", &stamp]);
    f.git(&warm, &["checkout", "-q", "-b", "attached"]);
    let fresh = f.project("warm-fresh", ",branch='main'");
    let refused = f.cli(&fresh, "warm-guard", "get", false);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("no admitted Git tip"));
    assert!(!fresh.join("wang.lock").exists());
}
