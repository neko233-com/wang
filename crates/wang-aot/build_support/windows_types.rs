//! Input identity for the Windows freestanding types object only.
//! Keep the wire format in sync with Get-TypesMarker in build-aot-runtime.ps1.

use std::{fs, path::Path};

use sha2::{Digest, Sha256};

pub const PREFIX: &str = "wang_types_input_v1_";
pub const INPUTS: &str = include_str!("windows_types.inputs");

pub fn marker(src: &Path) -> Result<String, String> {
    let mut hash = Sha256::new();
    let mut seen = std::collections::BTreeSet::new();
    for name in INPUTS.lines() {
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
