use super::{open_owned_initial, run_owned_archive, run_owned_initial, OwnedWorkerShutdown};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use wang_core::driver::{self, Build};
use wang_core::wanglib;

mod archive_ceiling;
mod archive_overlap;
mod archive_supersession;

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
    let (initial, observer) = open_owned_initial(&path, true).unwrap();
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

// The paths in these two source templates are trusted, fixed leaves of this
// test's fresh local directory. Do not change cwd or the test process's env.
const WEAK_V1: &str = include_str!("../tests/fixtures/owned_archive_weak_v1.wang.txt");
const WEAK_V2: &str = include_str!("../tests/fixtures/owned_archive_weak_v2.wang.txt");
const WEAK_MARKERS: [&str; 6] = [
    "v1-worker-ready", "v2-entered", "allow-v1-return", "v1-returning",
    "allow-v2-exit", "v2-exiting",
];

struct RetirementFixture {
    dir: Fixture,
    wang_directory: String,
}

impl RetirementFixture {
    fn new() -> Self {
        Self::checked_local_directory(&std::env::temp_dir());
        let dir = Fixture::new();
        let wang_directory = Self::checked_local_directory(&dir.0);
        Self { dir, wang_directory }
    }

    fn checked_local_directory(dir: &Path) -> String {
        use std::os::windows::fs::MetadataExt;
        for ancestor in dir.ancestors() {
            if !ancestor.has_root() { continue; }
            let meta = fs::symlink_metadata(ancestor).unwrap();
            assert!(meta.is_dir() && meta.file_attributes() & 0x400 == 0,
                "retirement fixture requires ordinary local directories");
        }
        let literal = dir.to_str().expect("Unicode retirement fixture path").replace('\\', "/");
        let bytes = literal.as_bytes();
        assert!(bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":/"
            && bytes[3..].iter().all(|b| b.is_ascii_alphanumeric() || b" /_.-".contains(b))
            && literal[3..].split('/').all(|part| !matches!(part, "." | "..")),
            "retirement fixture requires a drive-rooted path safe as a Wang string literal");
        literal
    }

    fn source(&self, template: &str) -> String {
        assert!(template.contains("@OWNED_DIR@"));
        template.replace("@OWNED_DIR@", &self.wang_directory)
    }

    fn marker(&self, leaf: &str, expected: &[u8]) -> bool {
        match fs::read(self.dir.0.join(leaf)) {
            Ok(bytes) => bytes.as_slice() == expected,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => panic!("could not read fixed fixture marker {leaf}: {error}"),
        }
    }

    fn absent(&self, leaf: &str) -> bool {
        match fs::symlink_metadata(self.dir.0.join(leaf)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
            Ok(_) => false,
            Err(error) => panic!("could not inspect fixed fixture marker {leaf}: {error}"),
        }
    }

    fn release(&self, leaf: &str) {
        use std::io::Write;
        fs::OpenOptions::new().create_new(true).write(true)
            .open(self.dir.0.join(leaf)).unwrap().write_all(b"release").unwrap();
    }
}

impl Drop for RetirementFixture {
    fn drop(&mut self) {
        // Drop never follows a directory or does a recursive removal.
        for leaf in WEAK_MARKERS.into_iter().chain(STOP_MARKERS) { let _ = fs::remove_file(self.dir.0.join(leaf)); }
    }
}

fn await_retirement_marker(label: &str, ready: impl Fn() -> bool) {
    use std::time::{Duration, Instant};
    let until = Instant::now() + Duration::from_secs(4);
    while !ready() {
        assert!(Instant::now() < until, "timed out waiting for {label}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn watched_archive_old_graph_retires_before_live_successor_exits() {
    let fixture = RetirementFixture::new();
    let path = fixture.dir.path();
    let stage = fixture.dir.0.join("staged.wanglib");
    archive(&path, &fixture.source(WEAK_V1));
    archive(&stage, &fixture.source(WEAK_V2));
    let (initial, observer) = open_owned_initial(&path, true).unwrap();
    assert!(observer.is_some());
    // Take only a Weak of the actual initial installation, not of a second
    // decode. Moving the package into the owner adds no proof-side strong Arc.
    let old = std::sync::Arc::downgrade(&initial.package().program);

    let completion = std::thread::scope(|scope| {
        let controller = scope.spawn(|| {
            await_retirement_marker("v1 ordinary worker ready", || {
                fixture.marker("v1-worker-ready", b"ready")
            });
            fs::rename(&stage, &path).unwrap();

            await_retirement_marker("v2 committed entry on retained state", || {
                fixture.marker("v2-entered", b"211:11")
            });
            assert!(fixture.absent("allow-v1-return") && fixture.absent("v1-returning"));
            assert!(old.strong_count() != 0, "parked v1 task lost its checked program");
            fixture.release("allow-v1-return");

            await_retirement_marker("v1 final helper on its old project", || {
                fixture.marker("v1-returning", b"117")
            });
            await_retirement_marker("old installed project loses its last owner", || {
                old.strong_count() == 0
            });
            // The running v2 root must still cross its own release before
            // it can return success. VM destruction cannot satisfy this wait.
            assert!(fixture.absent("allow-v2-exit") && fixture.absent("v2-exiting"));
            fixture.release("allow-v2-exit");
        });
        let completion = run_owned_initial(&path, initial, observer);
        controller.join().unwrap();
        completion
    });
    assert_eq!(completion.exit_code, 36);
    assert!(fixture.marker("v2-exiting", b"36"));
    assert!(completion.watcher_joined);
    let workers = completion.workers.expect("the owner must attest its worker pool");
    assert!(workers.joined > 0);
    assert_eq!(workers.panicked, 0);
}


#[test]
fn owned_archive_digest_skips_restored_live_bytes_at_vm_boundary() {
    const LIVE: &str = r#"
hot var points: int64 = 10;
fn main() -> int64 {
    points += 1;
    return points;
}
"#;
    const REJECTED: &str = include_str!("../../../tests/fixtures/owned-archive-rollback-recovery/rejected.wang");
    const RECOVERY: &str = r#"
hot var points: int64 = 100;
fn main() -> int64 { return points + 25; }
"#;
    let fixture = Fixture::new();
    let path = fixture.path();
    archive(&path, LIVE);
    let raw_live = fs::read(&path).unwrap();
    let (first, observer) = open_owned_initial(&path, true).unwrap();
    let mut observer = observer.expect("the owned watch must keep an exact observer");
    let mut vm = wang_core::Vm::new(wang_core::host::StdHost::with_args(Vec::new()));
    first.install(&mut vm).unwrap();
    let slot = vm.reload_slot();

    assert_eq!(vm.run().unwrap(), 11);
    fixture.replace(REJECTED);
    let rejected = observer.poll_owned_native_until_stopped(&path, || false).unwrap().unwrap();
    assert!(wang_core::Vm::<wang_core::host::StdHost>::publish_owned_observed_archive(&slot, rejected));
    assert_eq!(vm.run().unwrap(), 12, "initializer failure keeps the old hot value and entry");
    assert_eq!(vm.reload_count, 0);

    let staged = fixture.0.join("staged.wanglib");
    fs::write(&staged, &raw_live).unwrap();
    fs::rename(staged, &path).unwrap();
    let restored = observer.poll_owned_native_until_stopped(&path, || false).unwrap().unwrap();
    assert!(wang_core::Vm::<wang_core::host::StdHost>::publish_owned_observed_archive(&slot, restored));
    assert_eq!(vm.run().unwrap(), 13);
    assert_eq!(vm.reload_count, 0, "the VM must consume but not publish the still-installed bytes");

    fixture.replace(RECOVERY);
    let recovery = observer.poll_owned_native_until_stopped(&path, || false).unwrap().unwrap();
    assert!(wang_core::Vm::<wang_core::host::StdHost>::publish_owned_observed_archive(&slot, recovery));
    assert_eq!(vm.run().unwrap(), 38);
    assert_eq!(vm.reload_count, 1, "a distinct checked image still commits normally");
}


const STOP_FIXTURE: &str = include_str!("../tests/fixtures/owned_archive_cooperative_stop.wang.txt");
const STOP_MARKERS: [&str; 7] = [
    "stop-worker-ready", "stop-root-nested-ready", "allow-stop-nested-return",
    "stop-nested-return", "stop-root-tail", "allow-stop-worker-return", "stop-worker-finished",
];

#[test]
fn caller_stop_retires_owned_root_at_boundary_without_cancelling_worker() {
    use super::{run_owned_archive_until, OwnedArchiveRunOutcome, OwnedArchiveStop};
    let fixture = RetirementFixture::new();
    let path = fixture.dir.path();
    archive(&path, &fixture.source(STOP_FIXTURE));
    let stop = OwnedArchiveStop::new();
    let completion = std::thread::scope(|scope| {
        let controller = scope.spawn(|| {
            await_retirement_marker("finite accepted worker entered", || {
                fixture.marker("stop-worker-ready", b"worker")
            });
            await_retirement_marker("old root inside its nested helper", || {
                fixture.marker("stop-root-nested-ready", b"nested")
            });
            assert!(fixture.absent("stop-nested-return") && fixture.absent("stop-worker-finished"));
            assert!(stop.request_stop());
            assert!(!stop.request_stop(), "stop requests are monotonic and idempotent");
            fixture.release("allow-stop-nested-return");

            await_retirement_marker("nested helper finishes after stop request", || {
                fixture.marker("stop-nested-return", b"107")
            });
            assert!(fixture.absent("stop-worker-finished") && fixture.absent("stop-root-tail"));
            fixture.release("allow-stop-worker-return");
        });

        let result = run_owned_archive_until(&path, true, &stop);
        assert!(fixture.marker("stop-worker-finished", b"117"),
            "the controlled owner must not return before its accepted worker finished");
        controller.join().unwrap();
        result
    });

    assert_eq!(completion.outcome, OwnedArchiveRunOutcome::StoppedByOwner);
    assert!(fixture.marker("stop-nested-return", b"107"));
    assert!(fixture.absent("stop-root-tail"), "no next root statement after owner stop");
    assert!(completion.watcher_joined);
    let workers = completion.workers.expect("controlled Rust owner owns its worker pool");
    assert!(workers.joined > 0);
    assert_eq!(workers.panicked, 0);
}
