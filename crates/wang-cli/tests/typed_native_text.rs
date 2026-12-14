use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("wang-typed-text-{}-{id}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create scratch dir: {error}"),
            }
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn opaque_native_text_is_rejected_without_vm_fallback() {
    let scratch = Scratch::new();
    let source = scratch.0.join("main.wang");
    for (program, expected, native_type) in [
        (
            "class Entry { n: int; } fn main() { Io.Println(ToString(new Entry { n: 3 })); }",
            "Entry { n: 3 }\n",
            "Entry",
        ),
        (
            "fn main() { let erased: any = 3; Io.Println(ToString(erased)); }",
            "3\n",
            "any",
        ),
    ] {
        std::fs::write(&source, program).unwrap();
        let vm = Command::new(env!("CARGO_BIN_EXE_wang"))
            .arg("run")
            .arg(&source)
            .output()
            .unwrap();
        assert!(vm.status.success(), "{}", String::from_utf8_lossy(&vm.stderr));
        assert_eq!(vm.stdout, expected.as_bytes());
        let destination = scratch.0.join("out");
        let native = Command::new(env!("CARGO_BIN_EXE_wang"))
            .arg("build")
            .arg(&source)
            .arg("--no-plugins")
            .arg("-o")
            .arg(&destination)
            .output()
            .unwrap();
        assert!(!native.status.success(), "native opaque text must fail before producing an app");
        let diagnostic = String::from_utf8_lossy(&native.stderr);
        assert!(diagnostic.contains("`ToString`: AOT cannot render value of type"), "{diagnostic}");
        assert!(diagnostic.contains(native_type), "{diagnostic}");
        assert!(!destination.join("wang.pack.json").exists());
        assert!(!destination.join("main.exe").exists() && !destination.join("main").exists());
    }
}
