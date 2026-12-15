use super::{open_initial, run_owned_archive, run_owned_initial, OwnedWorkerShutdown};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use wang_core::driver::{self, Build};
use wang_core::wanglib;

const ONCE: &str = include_str!("../tests/fixtures/owned_archive_once.wang.txt");
const OLD: &str = include_str!("../tests/fixtures/owned_archive_watch_v1.wang.txt");
const NEW: &str = include_str!("../tests/fixtures/owned_archive_watch_v2.wang.txt");
const COLD_WORKER: &str = include_str!("../tests/fixtures/owned_archive_cold_worker.wang.txt");
const COLD_ERROR: &str = include_str!("../tests/fixtures/owned_archive_cold_error.wang.txt");

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let slot = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("wang-owned-host-{}-{time}-{slot}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    fn path(&self) -> PathBuf { self.0.join("service.wanglib") }

    fn replace(&self, text: &str) {
        let staged = self.0.join("staged.wanglib");
        archive(&staged, text);
        fs::rename(staged, self.path()).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for name in ["service.wanglib", "staged.wanglib"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn archive(path: &Path, text: &str) {
    let project = driver::build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap();
    let build = Build::from_checked(project, path.parent().unwrap().to_path_buf(), "owned-test", "0.1.0");
    let image = wanglib::encode_for(&build, "server").unwrap();
    fs::write(path, image).unwrap();
}

#[test]
fn owned_archive_once_finishes_real_worker_after_successful_main() {
    let fixture = Fixture::new();
    archive(&fixture.path(), ONCE);
    let result = run_owned_archive(&fixture.path(), false);
    assert_eq!(result.exit_code, 19);
    assert!(!result.watcher_joined);
    let workers = result.workers.unwrap();
    assert!(workers.joined > 0);
    assert_eq!(workers.panicked, 0);
}

#[test]
fn owned_archive_watch_publishes_real_replacement_then_joins_watcher_and_workers() {
    let fixture = Fixture::new();
    let path = fixture.path();
    archive(&path, OLD);
    // Exactly the production first open: a checked old generation and a
    // watcher seeded with its original fingerprint. Replace after this read
    // to avoid relying on a sleep to keep the first open on the old image.
    let (initial, observer) = open_initial(&path, true).unwrap();
    assert!(observer.is_some());
    fixture.replace(NEW);
    let result = run_owned_initial(&path, initial, observer);
    assert_eq!(result.exit_code, 37, "v2 must compute from the preserved v1 hot value; v1 exits 91");
    assert!(result.watcher_joined);
    let workers = result.workers.unwrap();
    assert!(workers.joined > 0);
    assert_eq!(workers.panicked, 0);
}

#[test]
fn owned_archive_cold_worker_refuses_before_any_admission() {
    let fixture = Fixture::new();
    archive(&fixture.path(), COLD_WORKER);
    let result = run_owned_archive(&fixture.path(), true);
    assert_eq!(result.exit_code, 3);
    assert!(!result.watcher_joined);
    assert_eq!(result.workers, Some(OwnedWorkerShutdown::default()));
}

#[test]
fn owned_archive_cold_fault_reports_original_failure_before_empty_shutdown() {
    let fixture = Fixture::new();
    archive(&fixture.path(), COLD_ERROR);
    let result = run_owned_archive(&fixture.path(), false);
    assert_eq!(result.exit_code, 3);
    assert!(!result.watcher_joined);
    assert_eq!(result.workers, Some(OwnedWorkerShutdown::default()));
}