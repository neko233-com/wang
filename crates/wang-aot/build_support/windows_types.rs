//! Input identity for the Windows freestanding types object only.
//! Keep the wire format in sync with Get-TypesMarker in build-aot-runtime.ps1.

use std::{fs, path::Path};

use sha2::{Digest, Sha256};

pub const PREFIX: &str = "wang_types_input_v1_";
pub fn marker(src: &Path, list: &Path) -> Result<String, String> {
    // Build-script binaries can be reused across checkouts. Resolve the ordered
    // input list from this checkout at execution, not when rustc built the script.
    println!("cargo:rerun-if-changed={}", list.display());
    let inputs = fs::read_to_string(list).map_err(|e| format!("cannot read {}: {e}", list.display()))?;
    let mut hash = Sha256::new();
    let mut seen = std::collections::BTreeSet::new();
    for name in inputs.lines() {
        if !name.split_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && stem.bytes().all(|c| c.is_ascii_lowercase() || c == b'_' || c.is_ascii_digit())
                && matches!(ext, "c" | "inc" | "h")
        }) || !seen.insert(name)
        {
            return Err(format!("invalid or duplicate Windows types input: {name}"));
        }
        let file = src.join(name);
        println!("cargo:rerun-if-changed={}", file.display());
        let data = fs::read(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        for field in [name.as_bytes(), data.as_slice()] {
            hash.update((field.len() as u64).to_le_bytes());
            hash.update(field);
        }
    }
    if !seen.contains("runtime_types.c") {
        return Err("Windows types input list must include runtime_types.c".into());
    }
    Ok(format!("{PREFIX}{:x}", hash.finalize()))
}
