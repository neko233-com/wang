use super::*;
use crate::driver::{build_sources, Build};
use crate::host::BufferHost;
use crate::wanglib::{self, ArchiveWatch};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};
use std::sync::atomic::AtomicUsize;

const INITIAL: &str = include_str!(
    "../../../../../tests/fixtures/abi2-archive-capability-ceiling/main.wang"
);

fn bytes(source: &str, allowed: Option<&[&str]>) -> Vec<u8> {
    let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut build = Build::from_checked(program, ".".into(), "archive-authority", "1");
    build.allowed_modules = allowed.map(|names| names.iter().map(|name| (*name).to_owned()).collect());
    wanglib::encode_for(&build, "server").unwrap()
}

fn stamp(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

struct ImageFile(PathBuf);

impl Drop for ImageFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("image.wanglib"));
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn cli_archive_has_nonwidening_capability_ceiling() {
    assert_eq!(wanglib::ABI_VERSION, 2);
    let open = bytes("fn main() {}", None);
    let empty = bytes("fn main() {}", Some(&[]));
    assert_eq!(wanglib::open_bytes(&open).unwrap().runtime_capability_ceiling(), None);
    assert_eq!(wanglib::open_bytes(&empty).unwrap().runtime_capability_ceiling(), Some(BTreeSet::new()));

    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("wang-cli-archive-ceiling-{}-{sequence}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = ImageFile(dir);
    let path = file.0.join("image.wanglib");
    let initial = bytes(INITIAL, Some(&["Io", "Math"]));
    fs::write(&path, &initial).unwrap();

    let (first, mut watch) = ArchiveWatch::open_observed(&path).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load_cli_observed_archive(first).unwrap();
    assert_eq!(vm.allowed_modules, Some(BTreeSet::from(["Io".to_owned(), "Math".to_owned()])));
    assert_eq!(vm.installed_archive_image, Some(stamp(&initial)));
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "11\n");
    let slot = vm.reload_slot();

    let next = bytes(
        "hot var visits: int = 99; fn main() { visits += 10; Io.Println(visits); }",
        Some(&["Io"]),
    );
    fs::write(&path, &next).unwrap();
    assert!(watch.poll_cli_reload(&path, &slot, |_| "narrower committed".into()).unwrap());
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "21\n");
    assert_eq!(vm.host().take_err(), "narrower committed\n");
    assert_eq!(vm.reload_count, 1);
    let installed = vm.project().unwrap().clone();
    let image = Some(stamp(&next));
    assert_eq!(vm.installed_archive_image, image);

    // Both are independently valid ABI2 images. The extra advertised
    // capability is not used; only the installed ceiling decides admission.
    let candidate = r#"
        hot var visits: int = 0;
        fn mark() -> int { Io.Println("candidate initialized"); return 1; }
        let staged: int = mark();
        fn main() { Io.Println(staged); }
    "#;
    for (allowed, output, reason) in [
        (Some(&["Io", "Math"][..]), "31\n", "additional module(s): Math"),
        (None, "41\n", "the candidate is unrestricted"),
    ] {
        let wider = bytes(candidate, allowed);
        assert!(wanglib::open_bytes(&wider).is_ok());
        fs::write(&path, &wider).unwrap();
        assert!(watch.poll_cli_reload(&path, &slot, |_| "must not commit".into()).unwrap());
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().take_out(), output);
        let rejection = vm.host().take_err();
        assert_eq!(rejection.lines().count(), 1);
        assert!(rejection.contains("E_HOT_RELOAD_POLICY_WIDEN") && rejection.contains(reason));
        assert!(!rejection.contains("must not commit"));
        assert!(Arc::ptr_eq(vm.project().unwrap(), &installed));
        assert_eq!(vm.installed_archive_image, image);
        assert_eq!(vm.allowed_modules, Some(BTreeSet::from(["Io".to_owned()])));
        assert_eq!(vm.reload_count, 1);
    }

    // A corrected image with the same ceiling can still commit.
    let repaired = bytes(
        "hot var visits: int = 0; fn main() { visits += 100; Io.Println(visits); }",
        Some(&["Io"]),
    );
    fs::write(&path, &repaired).unwrap();
    assert!(watch.poll_cli_reload(&path, &slot, |_| "repaired committed".into()).unwrap());
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "141\n");
    assert_eq!(vm.host().take_err(), "repaired committed\n");
    assert_eq!(vm.installed_archive_image, Some(stamp(&repaired)));
    assert_eq!(vm.reload_count, 2);
}
