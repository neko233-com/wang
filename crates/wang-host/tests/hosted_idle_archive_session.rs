#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use wang_core::{driver::{build_sources, Build}, host::BufferHost, wanglib};
use wang_host::{HostedArchiveSession, HostedArchiveUpdate};

fn archive(increment: i32, entry: &str, initializer: &str) -> Vec<u8> {
    let text = format!(
        "hot var count: int32 = 10; pub fn {entry}() -> int32 {{ count += {increment}; return count; }} {initializer}",
    );
    let checked = build_sources("main.wang", &[("main.wang".into(), text)]).unwrap();
    let build = Build::from_checked(checked, ".".into(), "hosted-game-tick", "1");
    wanglib::encode_for(&build, "server").unwrap()
}

#[test]
fn ordinary_hosted_tick_commits_exact_idle_update_without_main() {
    let first = archive(1, "Tick", "");
    let missing = archive(100, "Other", "");
    let trap = archive(100, "Tick",
        "fn bad() -> int32 { Assert(false); return 0; } let unpublished: int32 = bad();");
    let second = archive(10, "Tick", "");

    let mut game = HostedArchiveSession::open(BufferHost::new(), &first, "Tick").unwrap();
    let before = game.installed_image().unwrap();
    assert_eq!(game.step().unwrap(), 11);
    for rejected in [b"not an archive".as_slice(), missing.as_slice(), trap.as_slice()] {
        assert!(game.apply(rejected).is_err());
        assert_eq!(game.installed_image(), Some(before));
    }
    assert_eq!(game.apply(&first).unwrap(), HostedArchiveUpdate::Unchanged);
    assert_eq!(game.step().unwrap(), 12);
    assert_eq!(game.apply(&second).unwrap(), HostedArchiveUpdate::Committed);
    assert_ne!(game.installed_image(), Some(before));
    assert_eq!(game.step().unwrap(), 22);
    assert_eq!(game.apply(&second).unwrap(), HostedArchiveUpdate::Unchanged);
    assert_eq!(game.step().unwrap(), 32);
}
