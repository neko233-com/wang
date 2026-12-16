use super::*;
use crate::{
    driver::{build_sources, Build},
    host::BufferHost,
    wanglib::{self, ArchiveWatch},
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
};

fn encode_archive(source: &str, allowed: &[&str]) -> Vec<u8> {
    let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut build = Build::from_checked(program, ".".into(), "image-stamp", "1");
    build.allowed_modules = Some(allowed.iter().map(|name| (*name).into()).collect());
    wanglib::encode_for(&build, "server").unwrap()
}

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("image.wanglib"));
        let _ = fs::remove_dir(&self.0);
    }
}

#[derive(Default)]
struct InterruptingHost {
    buffer: BufferHost,
    committed_writes: usize,
}

impl Host for InterruptingHost {
    fn print(&mut self, text: &str) {
        if text == "commit buffer\n" {
            self.committed_writes += 1;
            panic!("fixture interrupted post-commit output");
        }
        self.buffer.print(text);
    }

    fn eprint(&mut self, text: &str) {
        self.buffer.eprint(text);
    }

    fn now_ms(&mut self) -> i64 {
        0
    }
}

fn put(path: &Path, source: &str, allowed: &[&str]) -> [u8; 32] {
    let bytes = encode_archive(source, allowed);
    fs::write(path, &bytes).unwrap();
    Sha256::digest(&bytes).into()
}

#[test]
fn archive_stamp_commits_before_host_output_and_survives_rejection() {
    let dir = std::env::temp_dir().join(format!("wang-archive-stamp-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let fixture = Fixture(dir);
    let path = fixture.0.join("image.wanglib");
    let initial = put(
        &path,
        "hot var visits: int = 7; fn main() {} fn current() -> int { return visits; }",
        &["Io", "Math"],
    );
    let (first, mut watch) = ArchiveWatch::open_observed(&path).unwrap();
    let mut vm = Vm::new(InterruptingHost::default());
    vm.load_cli_observed_archive(first).unwrap();
    assert_eq!(vm.installed_archive_image, Some(initial));
    let prior = vm.project().unwrap().clone();
    let slot = vm.reload_slot();
    // Use the real restartable boundary, but do not unwind through a Wang frame.
    vm.publication_phase = PublicationPhase::RestartableMain;
    vm.call_depth = 1;

    let rejected = put(
        &path,
        r#"hot var visits: int = 999;
            fn stage() -> int { Io.Println("discarded buffer"); return 1; }
            let staged: int = stage();
            fn fail(n: int) -> int { return staged / n; }
            let failure: int = fail(0);
            fn main() {}"#,
        &["Io"],
    );
    assert_ne!(rejected, initial);
    assert!(watch
        .poll_cli_reload(&path, &slot, |_| "not installed".into())
        .unwrap());
    assert!(
        vm.poll_reload_boundary().is_ok(),
        "rejection is not a restart"
    );
    assert_eq!(vm.installed_archive_image, Some(initial));
    assert!(Arc::ptr_eq(&prior, vm.project().unwrap()));
    assert_eq!(vm.reload_count, 0);
    assert_eq!(
        vm.allowed_modules,
        Some(BTreeSet::from(["Io".into(), "Math".into()]))
    );
    assert_eq!(vm.host().committed_writes, 0);
    assert!(vm.host().buffer.take_out().is_empty());
    let rejection = vm.host().buffer.take_err();
    assert!(
        rejection.contains("failed to initialize global `failure`"),
        "{rejection}"
    );
    assert!(!rejection.contains("not installed"));

    let committed = put(
        &path,
        r#"hot var visits: int = 999;
            fn stage() -> int { Io.Println("commit buffer"); return 25; }
            let staged: int = stage();
            fn main() {}
            fn current() -> int { return visits + staged; }"#,
        &["Io"],
    );
    assert!(watch
        .poll_cli_reload(&path, &slot, |_| "not reached".into())
        .unwrap());
    let interrupted = panic::catch_unwind(AssertUnwindSafe(|| vm.poll_reload_boundary()))
        .expect_err("the actual post-commit host write must unwind");
    assert_eq!(
        interrupted.downcast_ref::<&str>(),
        Some(&"fixture interrupted post-commit output")
    );
    let installed = vm.project().unwrap().clone();
    assert!(!Arc::ptr_eq(&prior, &installed));
    assert_eq!(vm.installed_archive_image, Some(committed));
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.allowed_modules, Some(BTreeSet::from(["Io".into()])));
    assert_eq!(vm.host().committed_writes, 1);
    assert!(vm.host().buffer.take_err().is_empty());

    // A new exact observer can offer the same bytes even though the original
    // watcher naturally skips them. The live VM must not initialize twice.
    let (same, _) = ArchiveWatch::open_observed(&path).unwrap();
    assert!(PendingReload::offer_cli_archive(
        &slot,
        same,
        "duplicate".into()
    ));
    assert!(vm.poll_reload_boundary().is_ok());
    assert_eq!(vm.reload_count, 1);
    assert_eq!(vm.host().committed_writes, 1);
    assert!(vm.host().buffer.take_err().is_empty());
    assert!(Arc::ptr_eq(&installed, vm.project().unwrap()));

    vm.publication_phase = PublicationPhase::Idle;
    vm.call_depth = 0;
    assert_eq!(
        vm.run_function(0, "current", vec![]).unwrap().as_i64(),
        Some(32)
    );
}
