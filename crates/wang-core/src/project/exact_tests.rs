use super::*;
use std::{fs, io::Write};

struct Fixture {
    root: PathBuf,
    dirs: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Fixture {
    fn new() -> Self {
        let input = std::env::var_os("WANG_TEST_EXACT_WORKSPACE_DIR")
            .expect("exact workspace test requires a provisioned empty runner directory");
        let local = LocalWorkspaceRoot::open(Path::new(&input)).unwrap();
        assert!(fs::read_dir(local.path()).unwrap().next().transpose().unwrap().is_none());
        let root = local.admit_direct_child(Path::new("exact-project-fixture")).unwrap();
        fs::create_dir(&root).unwrap();
        Self { root, dirs: Vec::new(), files: Vec::new() }
    }

    fn dir(&mut self, relative: &str) {
        let dir = self.root.join(relative);
        fs::create_dir(&dir).unwrap();
        self.dirs.push(dir);
    }

    fn file(&mut self, relative: &str, bytes: &str) {
        let path = self.root.join(relative);
        let mut file = fs::File::create_new(&path).unwrap();
        self.files.push(path);
        file.write_all(bytes.as_bytes()).unwrap();
    }

    fn package(&mut self, relative: &str, package: &str) {
        let dir = Path::new(relative);
        let write = |leaf| dir.join(leaf).to_str().unwrap().to_owned();
        self.file(&write("wang.toml"), &format!(
            "[package]\nname='{package}'\nversion='0.0.1'\nentry='main.wang'\n"
        ));
        self.file(&write("main.wang"), "fn main() {}");
    }

    fn workspace(&self, members: &str, recursive: &str) {
        let path = self.root.join(PROJECT_FILE);
        assert!(self.files.contains(&path));
        fs::write(path, format!("[workspace]\nmembers=[{members}]\n{recursive}")).unwrap();
    }

    fn names(&self) -> Vec<String> {
        discover(&self.root).unwrap().unwrap().members.iter()
            .map(|project| project.name().to_owned()).collect()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for path in self.files.iter().rev() { let _ = fs::remove_file(path); }
        for path in self.dirs.iter().rev() { let _ = fs::remove_dir(path); }
        let _ = fs::remove_dir(&self.root);
    }
}

#[test]
#[ignore = "writes only tiny owned manifests/sources under WANG_TEST_EXACT_WORKSPACE_DIR"]
fn exact_workspace_members_skip_nested_packages_and_require_direct_manifests() {
    let mut fixture = Fixture::new();
    for dir in ["packages", "packages/game", "packages/game/nested", "assets", "assets/deep", "missing"] {
        fixture.dir(dir);
    }
    fixture.package(".", "root");
    fixture.package("packages/game", "game");
    fixture.package("packages/game/nested", "nested");
    // A direct root lacking a manifest is never a synthetic package in exact mode.
    fixture.file("missing/main.wang", "fn main() {}");
    fixture.file(PROJECT_FILE, "[workspace]\nmembers=['.']\n");
    assert_eq!(fixture.names(), ["root", "game", "nested"]);

    // The legacy walk must attempt to parse this nested poison manifest.
    fixture.file("assets/deep/wang.toml", "[package]]");
    let recursive = discover(&fixture.root).err().expect("default discovery still descends");
    assert!(recursive.contains("invalid") && recursive.contains("wang.toml"), "{recursive}");

    fixture.workspace("'packages/ga*','./packages/game','.'", "recursive=false");
    assert_eq!(fixture.names(), ["root", "game"]);
    let local = LocalWorkspaceRoot::open(&fixture.root).unwrap();
    let restricted = discover_local_workspace(&local).unwrap();
    assert_eq!(restricted.members.iter().map(|p| p.name()).collect::<Vec<_>>(), ["root", "game"]);

    for (member, diagnostic) in [
        ("'missing'", "missing its direct manifest"),
        ("'assets/deep'", "invalid"),
        ("'absent'", "does not exist"),
        ("'packages/no-match*'", "matched no package directories"),
        ("'../outside'", "invalid exact workspace member"),
        ("'packages/*/nested'", "invalid exact workspace member"),
    ] {
        fixture.workspace(member, "recursive=false");
        let err = discover(&fixture.root).err().expect("invalid direct member");
        assert!(err.contains(diagnostic), "{err}");
    }
}
