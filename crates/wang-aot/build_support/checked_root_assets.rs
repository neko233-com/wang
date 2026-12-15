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

// Parse the reviewed hash, not the object's digest. The compiler binary
// carries the approved six pins even if a file changes after build.rs.
fn approved(line: Option<&str>, role: &str) -> Result<[u8; 32], String> {
    let invalid = "invalid checked-task-root release receipt";
    let hash = line.and_then(|s| s.split_once(' '))
        .filter(|(name, hash)| *name == role && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|(_, hash)| hash).ok_or(invalid)?;
    let mut pin = [0u8; 32];
    for (i, byte) in pin.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hash[2 * i..2 * i + 2], 16).map_err(|_| invalid)?;
    }
    if pin == [0; 32] { return Err(invalid.into()); }
    Ok(pin)
}
fn bundle(root: &Path) -> Result<String, String> {
    let receipt = fs::read_to_string(root.join("build_support/checked_root_v1.sha256"))
        .map_err(|_| "no approved checked-task-root runtime for this compiler")?;
    let mut lines = receipt.lines();
    let mut pins = Vec::<[u8; 32]>::new();
    let mut objects = Vec::new();
    for (name, path) in ROLES {
        let expected = approved(lines.next(), name)?;
        let bytes = fs::read(root.join(path)).map_err(|_| format!("missing checked-task-root {name}"))?;
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        if bytes.is_empty() || digest != expected || pins.contains(&expected) {
            return Err(format!("checked-task-root {name} does not match release receipt"));
        }
        pins.push(expected);
        if name != "chkstk.asm" {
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
    format!("fn embedded() -> Result<([Hash; 6], [&'static [u8]; 5]), String> {{ {body} }}\n")
}
