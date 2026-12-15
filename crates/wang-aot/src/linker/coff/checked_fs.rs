//! Closed Win64 Console link. Select via a driver-owned source, not
//! cache bytes, an arbitrary Build, a dynamic path or an environment flag.
use super::{link_pe32plus, map_section, parse_coff, reach, ObjIn};
use crate::checked_root::emit::{Generated, Selected};
use crate::{AotError, NativeBuild, WindowsSubsystem};
use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}};
use wang_core::driver::CheckedNativeSource;

mod assets;
mod closure;
#[cfg(not(wang_private_fs_root_retire_witness))]
include!(concat!(env!("OUT_DIR"), "/checked_root_assets.rs"));
#[cfg(wang_private_fs_root_retire_witness)]
include!(concat!(env!("OUT_DIR"), "/checked_root_retire_witness_assets.rs"));
#[cfg(wang_private_fs_root_retire_witness)]
use self::embedded_retire_witness as embedded;

const CODE: usize = 0;
const FS: usize = 1;
const STACK: usize = 2;
const TYPES: usize = 3;
const SYNC: usize = 4;
const LOG: usize = 5;
const ROLES: [&str; 6] = ["checked", "entry-fs", "chkstk", "types", "sync", "log"];

type Hash = [u8; 32];

fn field(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

struct Verified {
    generated: Generated,
    runtime: [&'static [u8]; 5],
    digest: String,
    proof: closure::Evidence,
}

fn target() -> Result<(), AotError> {
    if !crate::native_object_cache_supported(false, None)
        || std::env::var_os("WANG_AOT_RELOC").is_some()
    {
        return Err(AotError::config(
            "checked task root requires host Windows x64 MSVC self-link without toolchain overrides",
        ));
    }
    Ok(())
}

fn order<'a>(code: &'a [u8], [fs, stack, types, sync, log]: [&'a [u8]; 5]) -> [&'a [u8]; 6] {
    [code, fs, stack, types, sync, log]
}

fn pair(source: &CheckedNativeSource) -> Result<Verified, AotError> {
    target()?;
    let mut h = Sha256::new();
    field(&mut h, b"Wang/Win64/Console/FS/ENTRY_V1/AMD64/ASLR/no-plugins");
    let selected = Selected::from_source(source, |v| field(&mut h, v))
        .map_err(AotError::unsupported)?;
    let (pins, runtime) = embedded().map_err(AotError::config)?;
    assets::authenticate(&pins, runtime, &mut h).map_err(AotError::config)?;
    let generated = selected.emit().map_err(AotError::unsupported)?;
    let proof = closure::preflight(&order(&generated.bytes, runtime))
        .map_err(AotError::linker_internal)?;
    // All selected hooks survive as their own live providers. Body-fault
    // may be retained by the runtime even when the body has no such edge.
    if proof.retained.is_empty() || !proof.externals.contains("ExitProcess")
        || proof.code_edges.contains(closure::HOOKS[3]) != generated.cancel
        || proof.code_edges.contains(closure::HOOKS[4]) != generated.abort
        || (generated.abort && proof.code_edges.contains(closure::HOOKS[6]))
        || !proof.code_edges.iter().all(|n| proof.entries.contains(n)
            || matches!(n.as_str(), "__chkstk" | "_chkstk"))
    {
        return Err(AotError::linker_internal("inconsistent checked FS reachability"));
    }
    field(&mut h, b"checked-root/verified-link-input/1");
    assets::bind(&mut h, ROLES[CODE], &generated.bytes);
    Ok(Verified { generated, runtime, digest: format!("{:x}", h.finalize()), proof })
}

// Exclusive staging in the destination volume, with no search/fallback
// and no reuse of a previous obj/exe. Only remove files we created here.
struct Staged(PathBuf);

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("program.obj"));
        let _ = fs::remove_file(self.0.join("program.exe"));
        let _ = fs::remove_dir(&self.0);
    }
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> AotError + '_ {
    move |e| AotError::config(format!("checked task root: {}: {e}", path.display()))
}

impl Verified {
    fn publish(self, dir: &Path, stem: &str) -> Result<(NativeBuild, String), AotError> {
        target()?;
        fs::create_dir_all(dir).map_err(io(dir))?;
        // A collision, including an interrupted build, cannot acquire
        // someone else's output directory or the right to clean it up.
        let folder = dir.join(format!(".wang-fs-root-{}", std::process::id()));
        fs::create_dir(&folder).map_err(io(&folder))?;
        let staging = Staged(folder);
        let obj = staging.0.join("program.obj");
        let exe = staging.0.join("program.exe");
        let generated = self.generated;
        let runtime = link_pe32plus(
            &order(&generated.bytes, self.runtime), &exe, WindowsSubsystem::Console,
        )?;
        if runtime.kept_entries != self.proof.entries {
            return Err(AotError::linker_internal("checked FS live providers changed at link"));
        }
        let linked_bytes = fs::metadata(&exe).map_err(io(&exe))?.len();
        let object = dir.join(format!("{stem}.obj"));
        let executable = dir.join(format!("{stem}.exe"));
        fs::write(&obj, &generated.bytes).map_err(io(&obj))?;
        fs::rename(&obj, &object).map_err(io(&object))?;
        fs::rename(&exe, &executable).map_err(io(&executable))?;
        Ok((NativeBuild {
            executable, object, target: target_lexicon::Triple::host().to_string(),
            retained_by: generated.retained_by, excluded_modules: Default::default(),
            requested_pruning: Default::default(), linked_bytes,
            pe_runtime: Some(runtime), metadata: generated.metadata,
        }, self.digest))
    }
}

/// Explicit host-only request. Returns fresh output and the link-input
/// SHA-256 (not a persistent cache key or a runtime completion receipt).
pub fn build_checked_task_root(
    source: &CheckedNativeSource,
    out: Option<&Path>,
) -> Result<(NativeBuild, String), AotError> {
    let verified = pair(source)?;
    let build = source.build();
    let dir = out.map(PathBuf::from).unwrap_or_else(|| build.root.join("build"));
    verified.publish(&dir, &crate::sanitize_file(&build.name))
}

// Pure link-input checks. Missing SDK assets reject an explicit request;
// no test here creates an executable or runs a task.
#[cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the release builder's five independently pinned COFF inputs"]
    fn fs_root_release_refuses_a_misordered_set() {
        let (pins, mut runtime) = embedded().expect("missing approved checked runtime set");
        assets::authenticate(&pins, runtime, &mut Sha256::new()).unwrap();
        runtime.swap(SYNC - 1, LOG - 1);
        let err = assets::authenticate(&pins, runtime, &mut Sha256::new()).unwrap_err();
        assert_eq!(err, "wrong sync bytes for checked FS");
    }
}
