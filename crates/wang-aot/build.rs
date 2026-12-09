//! Build-time asset manifest for the in-tree AOT linker.
//!
//! Precompiled freestanding runtime objects live in `assets/` and are produced
//! by `scripts/build-aot-runtime.ps1` (reproducible build, P2.10). They are NOT
//! committed to git: a fresh checkout without a local C compiler has no obj,
//! and the generated manifest simply lists whatever `.obj` files exist. The
//! linker reports a clear remediation error when the required runtime object is
//! missing instead of shelling out to `link.exe` or falling back to the VM.

use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let assets = manifest_dir.join("assets");
    println!("cargo:rerun-if-changed={}", assets.display());

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let target = out_dir.join("wang_aot_assets.rs");

    let mut entries = String::new();
    if let Ok(read) = fs::read_dir(&assets) {
        for entry in read.flatten() {
            let path = entry.path();
            let is_obj = path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext == "obj" || ext == "o")
                .unwrap_or(false);
            if !is_obj {
                continue;
            }
            let abs = path
                .canonicalize()
                .unwrap_or_else(|_| path.clone())
                .display()
                .to_string()
                .replace('\\', "/");
            let name = path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            entries.push_str(&format!(
                "(\"{name}\", include_bytes!(\"{abs}\")),\n"
            ));
        }
    }

    let code = format!(
        "/// Embedded precompiled runtime objects discovered at build time.\n\
        /// Each entry is `(file_name, object_bytes)`. The list order is\n\
        /// arbitrary; the linker selects objects by name prefix.\n\
        pub static EMBEDDED_ASSETS: &[(&str, &[u8])] = &[\n{entries}];\n"
    );
    fs::write(&target, code).expect("cannot write AOT asset manifest");
}
