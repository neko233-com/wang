//! Package the closed, opt-in Win64 checked task runtime. Ordinary FS
//! discovery is intentionally unchanged. Never use a discovered filename,
//! a build environment shortcut or an object's own bytes as its pin.
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const ROLES: [(&str, &str); 6] = [
    ("entry-fs", "assets/checked-root-v1/entry.obj"),
    ("chkstk", "assets/checked-root-v1/stack.obj"),
    ("types", "assets/runtime-types-x64-windows.obj"),
    ("sync", "assets/runtime-sync-x64-windows.obj"),
    ("log", "assets/runtime-log-x64-windows.obj"),
    ("chkstk.asm", "src/chkstk.asm"),
];

// The release recipe supplies a separate trusted input; these values
// are not generated here. Last line also binds the assembler source.
fn bundle(root: &Path) -> Result<String, String> {
    let receipt = fs::read_to_string(root.join("build_support/checked_root_v1.sha256"))
        .map_err(|_| "no approved checked-task-root runtime for this compiler")?;
    let mut lines = receipt.lines();
    let mut pins = Vec::<[u8; 32]>::new();
    let mut objects = Vec::new();
    for (name, path) in ROLES {
        let expected = lines.next().and_then(|line| line.split_once(' '))
            .filter(|(role, hash)| *role == name && hash.len() == 64
                && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(|(_, hash)| hash).ok_or("invalid checked-task-root release receipt")?;
        let bytes = fs::read(root.join(path)).map_err(|_| format!("missing checked-task-root {name}"))?;
        let digest = Sha256::digest(&bytes);
        if bytes.is_empty() || !format!("{digest:x}").eq_ignore_ascii_case(expected) {
            return Err(format!("checked-task-root {name} does not match release receipt"));
        }
        if name != "chkstk.asm" {
            pins.push(digest.into());
            objects.push(format!(
                "include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{path}\")) as &[u8]"
            ));
        }
    }
    if lines.next().is_some() {
        return Err("unexpected checked-task-root release input".into());
    }
    Ok(format!("Ok(({pins:?}, [{}]))", objects.join(",")))
}

pub fn render(root: &Path, msvc: bool) -> String {
    // Incomplete SDKs must still build ordinary targets. Only a checked
    // request sees the missing-pair error; it cannot enter another linker.
    let result = if msvc {
        println!("cargo:rerun-if-changed=build_support");
        println!("cargo:rerun-if-changed=src/chkstk.asm");
        bundle(root)
    } else {
        Err("checked task root requires a Windows x64 MSVC build".into())
    };
    let body = result.unwrap_or_else(|e| format!("Err({e:?}.into())"));
    format!("fn embedded() -> Result<([Hash; 5], [&'static [u8]; 5]), String> {{ {body} }}\n")
}
