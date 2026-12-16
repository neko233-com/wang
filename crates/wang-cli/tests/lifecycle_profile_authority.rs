//! Real stock Windows build front doors; generated VM bundles are never run.
#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

#[allow(dead_code)]
mod support;
#[path = "../src/native_test/windows_job.rs"]
mod windows_job;

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};

const MANIFEST: &str = "[package]\nname='lifecycle_authority'\nversion='1.0.0'\nentry='main.wang'\n\
[modules]\nallow=['Io']\n\
[modules.profiles.selected]\nallow=['Io']\n\
[modules.profiles.quiet]\nallow=['Math']\n";
const NO_EFFECTS: &str = "fn main() {}";
const MARKER: &str = "fn main() { Io.Println(\"checked-lifecycle-marker\"); }";

struct Fixture(PathBuf);

impl Fixture {
    fn new(phase: &str, main: &str) -> Self {
        assert!(matches!(phase, "before" | "after" | "on_fail"));
        let f = Self(support::exclusive_temp_dir("lifecycle-profile-authority"));
        fs::create_dir(f.0.join("private-home")).unwrap();
        fs::create_dir(f.0.join("hooks")).unwrap();
        fs::write(
            f.0.join("wang.toml"),
            format!("{MANIFEST}\n[build]\n{phase}='hooks/lifecycle.wang'\n"),
        ).unwrap();
        fs::write(f.0.join("main.wang"), main).unwrap();
        fs::write(f.0.join("hooks/lifecycle.wang"), MARKER).unwrap();
        f
    }

    fn build(&self, archive: bool, profile: Option<&str>, status: i32) -> windows_job::Capture {
        assert!(matches!(profile, None | Some("selected" | "quiet")));
        let home = self.0.join("private-home");
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap());
        let mut vars = BTreeMap::<&str, OsString>::new();
        for key in ["APPDATA", "HOME", "LOCALAPPDATA", "TEMP", "TMP", "USERPROFILE", "WANG_HOME"] {
            vars.insert(key, home.clone().into());
        }
        vars.insert("PATH", system.join("System32").into());
        vars.insert("SYSTEMROOT", system.clone().into());
        vars.insert("WINDIR", system.into());
        vars.insert("GIT_ALLOW_PROTOCOL", "none".into());
        let mut block = Vec::new();
        for (key, value) in vars {
            block.extend(OsStr::new(key).encode_wide());
            block.push(u16::from(b'='));
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);

        let mut tail = if archive {
            "build . --mode lib -o products".to_owned()
        } else {
            "build-bin . --backend vm --no-plugins -o products".to_owned()
        };
        if let Some(profile) = profile {
            tail.push_str(" --profile ");
            tail.push_str(profile);
        }
        let mut image = windows_job::Image::new(Path::new(env!("CARGO_BIN_EXE_wang")));
        image.cwd = Some(&self.0);
        image.tail = &tail;
        image.environment = Some(&block);
        let capture = image.capture(Some(Duration::from_secs(20))).unwrap();
        let stderr = String::from_utf8_lossy(&capture.stderr);
        assert!(capture.issues.is_empty(), "{tail}: {:?} {stderr}", capture.issues);
        assert_eq!(capture.status.as_ref().and_then(|s| s.code()), Some(status), "{tail}: {stderr}");
        capture
    }

    fn products(&self) -> PathBuf {
        self.0.join("products")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("owned lifecycle fixture retained at {}", self.0.display());
            return;
        }
        let Ok(temp) = env::temp_dir().canonicalize() else { return };
        if !self.0.canonicalize().is_ok_and(|path| path.parent() == Some(temp.as_path())) { return; }
        let products = self.products();
        for leaf in ["lifecycle_authority.exe", "wang.pack.json"] {
            let _ = fs::remove_file(products.join(leaf));
        }
        let _ = fs::remove_dir(products);
        let hooks = self.0.join("hooks");
        let _ = fs::remove_file(hooks.join("lifecycle.wang"));
        let _ = fs::remove_dir(hooks);
        let _ = fs::remove_dir(self.0.join("private-home"));
        let _ = fs::remove_file(self.0.join("main.wang"));
        let _ = fs::remove_file(self.0.join("wang.toml"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn denied_hook(capture: &windows_job::Capture) -> String {
    let out = String::from_utf8_lossy(&capture.stdout);
    let err = String::from_utf8_lossy(&capture.stderr);
    assert!(!out.contains("checked-lifecycle-marker"), "{out}");
    assert!(err.contains("E_MODULE_DENIED") && err.contains("Io"), "{err}");
    err.into_owned()
}

#[test]
fn ordinary_build_lifecycle_uses_the_invoking_packages_checked_profile() {
    let before = Fixture::new("before", NO_EFFECTS);
    let setup = before.build(true, Some("quiet"), 1);
    assert!(denied_hook(&setup).contains("build hook `before` failed to compile"));
    assert!(setup.stdout.is_empty());
    assert!(!before.products().exists());

    let after = Fixture::new("after", NO_EFFECTS);
    let post = after.build(false, Some("quiet"), 1);
    assert!(denied_hook(&post).contains("build hook `after` failed to compile"));
    assert!(String::from_utf8_lossy(&post.stdout).contains("wang-bin: wrote "));
    assert!(after.products().join("lifecycle_authority.exe").is_file());

    let fail = Fixture::new("on_fail", "fn main() -> int { return missing_lifecycle_binding; }");
    let failure = fail.build(false, Some("quiet"), 1);
    let err = denied_hook(&failure);
    assert!(err.contains("missing_lifecycle_binding") && err.contains("build failed"), "{err}");
    assert!(failure.stdout.is_empty());
    assert!(!fail.products().exists());

    for profile in [None, Some("selected")] {
        let allowed = Fixture::new("before", NO_EFFECTS);
        let success = allowed.build(false, profile, 0);
        assert!(success.stderr.is_empty(), "{:?}", success.stderr);
        let out = String::from_utf8_lossy(&success.stdout);
        let lines: Vec<_> = out.lines().collect();
        assert!(
            matches!(lines.as_slice(), ["checked-lifecycle-marker", product] if product.starts_with("wang-bin: wrote ")),
            "{out}"
        );
        assert!(allowed.products().join("lifecycle_authority.exe").is_file());
        assert!(allowed.products().join("wang.pack.json").is_file());
    }
}
