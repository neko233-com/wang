use super::{archive, open_owned_initial, Fixture};
use std::{fs, sync::Arc};
use wang_core::{
    driver::{build_sources, Build},
    host::BufferHost,
    wanglib::{self, LibPackage},
    Vm,
};

const INITIAL: &str = r#"
    hot var visits: int = 10;
    fn main() -> int { visits += 1; return visits; }
"#;
const QUEUED: &str = r#"
    hot var visits: int = 999;
    fn main() -> int { visits += 100; return visits; }
"#;

fn queued(package: &LibPackage) -> String {
    format!("queued {}", package.name)
}

#[test]
fn owned_archive_watch_withdraws_a_stale_offer_only_after_complete_refusal() {
    let disk = Fixture::new();
    let path = disk.path();
    archive(&path, INITIAL);
    let (first, observer) = open_owned_initial(&path, true).unwrap();
    let mut observer = observer.expect("real native owner watcher");
    let mut vm = Vm::new(BufferHost::new());
    first.install(&mut vm).unwrap();
    let live = vm.project().unwrap().clone();
    let slot = vm.reload_slot();
    assert_eq!(vm.run().unwrap(), 11);

    disk.replace(QUEUED);
    let valid = fs::read(&path).unwrap();
    assert!(observer
        .poll_owned_native_reload_until_stopped(&path, &slot, || false, queued)
        .unwrap()
        .is_some());
    let standby = Arc::downgrade(slot.lock().unwrap().as_ref().unwrap().program());
    assert_ne!(standby.strong_count(), 0);

    fs::remove_file(&path).unwrap();
    assert!(observer
        .poll_owned_native_reload_until_stopped(&path, &slot, || false, queued)
        .unwrap()
        .is_none());
    fs::write(&path, b"WANGLIB\x01{").unwrap();
    assert!(observer
        .poll_owned_native_reload_until_stopped(&path, &slot, || false, queued)
        .unwrap_err()
        .contains("invalid .wanglib header"));
    assert!(standby.ptr_eq(&Arc::downgrade(
        slot.lock().unwrap().as_ref().unwrap().program()
    )));
    assert!(Arc::ptr_eq(&live, vm.project().unwrap()));
    assert_eq!(vm.reload_count, 0);

    // A complete, independently checked desktop app is the wrong target for
    // the NativePlugin owner. It supersedes the queued server image without
    // ever becoming eligible or running an initializer.
    let app = build_sources(
        "main.wang",
        &[(
            "main.wang".into(),
            "fn main() -> int { return 901; }".into(),
        )],
    )
    .unwrap();
    let build = Build::from_checked(app, ".".into(), "unusable-app-replacement", "1");
    let wrong_target = wanglib::encode_for(&build, "app").unwrap();
    assert_eq!(wanglib::open_bytes(&wrong_target).unwrap().target, "app");
    fs::write(&path, &wrong_target).unwrap();
    assert!(observer
        .poll_owned_native_reload_until_stopped(&path, &slot, || true, queued)
        .unwrap()
        .is_none());
    assert_ne!(
        standby.strong_count(),
        0,
        "stopping cannot withdraw an offer"
    );
    let refusal = observer
        .poll_owned_native_reload_until_stopped(&path, &slot, || false, queued)
        .unwrap_err();
    assert_eq!(refusal, "E_ARCHIVE_TARGET: expected server, found app");
    assert!(slot.lock().unwrap().is_none());
    assert_eq!(standby.strong_count(), 0);
    assert_eq!(vm.run().unwrap(), 12);
    assert!(Arc::ptr_eq(&live, vm.project().unwrap()));
    assert_eq!(vm.reload_count, 0);
    assert!(vm.host().take_out().is_empty());
    assert!(vm.host().take_err().is_empty());

    // Once the complete rejected image is superseded, the exact valid bytes
    // can be offered again and genuinely commit against the live hot scalar.
    fs::write(&path, &valid).unwrap();
    assert!(observer
        .poll_owned_native_reload_until_stopped(&path, &slot, || false, queued)
        .unwrap()
        .is_some());
    let candidate = slot.lock().unwrap().as_ref().unwrap().program().clone();
    assert_eq!(vm.run().unwrap(), 112);
    assert!(Arc::ptr_eq(&candidate, vm.project().unwrap()));
    assert_eq!(vm.reload_count, 1);
}
