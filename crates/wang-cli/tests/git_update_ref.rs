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
        let output = fixture_process::run(self.command("git").arg("-C").arg(repo).args(args));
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

    fn get(&self, project: &Path, home: &str, update: bool, hash: &str, value: i64) -> Vec<u8> {
        let output = self.cli(project, home, "get", update);
        assert!(output.status.success(), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        let mut lines = text.lines();
        assert_eq!(lines.next(), Some("resolved 1 package(s)"));
        let cache = Path::new(lines.next().unwrap().trim());
        assert!(cache.starts_with(self.root.join(home).join("pkg")));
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
    let tag_a = f.get(&tag, "tag-home", true, &a, 11);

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
    assert_eq!(f.get(&tag, "tag-home", true, &a, 11), tag_a);
    assert_eq!(f.get(&tag, "tag-cold", true, &a, 11), tag_a);

    // Deleting the branch leaves a valid same-name tag and prior FETCH_HEAD.
    f.git(&f.origin, &["branch", "-d", "gameplay"]);
    f.reject(&branch, "warm", "cannot fetch the requested Git reference");
    assert_eq!(f.get(&branch, "warm", false, &b, 22), branch_b);

    // A newly cloned cache must not authorize silently retargeting a locked tag.
    f.git(&f.origin, &["tag", "-d", "gameplay"]);
    f.git(&f.origin, &["tag", "-a", "gameplay", "-m", "moved"]);
    f.reject(&tag, "tag-home", "locked Git tag changed");
    f.reject(&tag, "tag-fresh", "locked Git tag changed");
    assert_eq!(f.get(&tag, "tag-home", false, &a, 11), tag_a);

    f.git(&f.origin, &["tag", "next"]);
    let next = f.project("new-tag", ",tag='next'");
    fs::write(next.join("wang.lock"), &tag_a).unwrap();
    f.get(&next, "tag-home", true, &c, 33);

    let invalid = f.project("invalid", ",branch='bad..ref'");
    fs::write(invalid.join("wang.lock"), b"# preserve\r\nversion = 1\r\n").unwrap();
    f.reject(&invalid, "never-created", "invalid Git reference");
    assert!(!f.root.join("never-created").exists());
}
