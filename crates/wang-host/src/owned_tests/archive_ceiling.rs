use super::{open_owned_initial, Fixture};
use std::{fs, path::Path, sync::Arc};
use wang_core::{
    driver::{build_sources, Build},
    host::BufferHost,
    wanglib::{self, ArchiveWatch},
    Vm,
};

fn write_archive(path: &Path, source: &str, allowed: Option<&[&str]>) {
    let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut build = Build::from_checked(program, ".".into(), "owner-ceiling", "1");
    build.allowed_modules =
        allowed.map(|names| names.iter().map(|name| name.to_string()).collect());
    let bytes = wanglib::encode_for(&build, "server").unwrap();
    fs::write(path, bytes).unwrap();
}

const START: &str = r#"
    hot var visits: int = 10;
    fn main() -> int { visits += 1; return visits; }
"#;

const NARROWER: &str = r#"
    hot var visits: int = 999;
    fn main() -> int { visits += 10; return visits; }
"#;

const DENIED: &str = r#"
    hot var visits: int = 999;
    fn entered() -> int {
        Io.Println("a refused initializer ran");
        visits += 1000;
        return visits;
    }
    let initialized: int = entered();
    fn main() -> int { return initialized; }
"#;

#[test]
fn owned_archive_once_and_watched_loads_refuse_runtime_ceiling_widening() {
    for watched in [false, true] {
        let disk = Fixture::new();
        let path = disk.path();
        write_archive(&path, START, Some(&["Io", "Math"]));

        // Both real Rust-owner initial routes must carry the baked policy,
        // independently of the observer's own check of each new archive.
        let (first, watch) = open_owned_initial(&path, watched).unwrap();
        assert_eq!(watch.is_some(), watched);
        let mut vm = Vm::new(BufferHost::new());
        first.install(&mut vm).unwrap();
        let initial = vm.project().unwrap().clone();
        let slot = vm.reload_slot();
        let mut watch = watch.unwrap_or_else(|| ArchiveWatch::open_owned_native(&path).unwrap().1);
        let mut offer = |source: &str, allowed: Option<&[&str]>| {
            write_archive(&path, source, allowed);
            let observed = watch
                .poll_owned_native_until_stopped(&path, || false)
                .unwrap()
                .expect("valid, independently checked replacement");
            assert!(Vm::<BufferHost>::publish_owned_observed_archive(
                &slot, observed
            ));
        };

        assert_eq!(vm.run().unwrap(), 11);
        offer(DENIED, Some(&["Io", "Math", "Fs"]));
        assert_eq!(vm.run().unwrap(), 12);
        assert!(Arc::ptr_eq(&initial, vm.project().unwrap()));
        assert_eq!(vm.reload_count, 0);
        assert!(vm.host().take_out().is_empty());
        let rejected = vm.host().take_err();
        assert!(rejected.contains("E_HOT_RELOAD_POLICY_WIDEN"), "{rejected}");
        assert!(rejected.contains("additional module(s): Fs"), "{rejected}");

        offer(NARROWER, Some(&["Io"]));
        assert_eq!(vm.run().unwrap(), 22);
        assert_eq!(vm.reload_count, 1);
        let narrower = vm.project().unwrap().clone();
        assert!(!Arc::ptr_eq(&initial, &narrower));
        assert!(vm.host().take_err().is_empty());

        for (allowed, result, reason) in [
            (Some(&["Io", "Math"][..]), 32, "additional module(s): Math"),
            (None, 42, "the candidate is unrestricted"),
        ] {
            offer(DENIED, allowed);
            assert_eq!(vm.run().unwrap(), result);
            assert!(Arc::ptr_eq(&narrower, vm.project().unwrap()));
            assert_eq!(vm.reload_count, 1);
            assert!(vm.host().take_out().is_empty());
            let rejected = vm.host().take_err();
            assert!(rejected.contains("E_HOT_RELOAD_POLICY_WIDEN"), "{rejected}");
            assert!(rejected.contains(reason), "{rejected}");
        }
    }
}
