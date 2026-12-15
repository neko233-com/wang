//! Private, closed Win64 FS input. No ordinary selector, cache lookup,
//! cache write or asset discovery. A new grant object is always emitted;
//! nothing read from an old object cache can enter this link.
use super::{link_pe32plus, map_section, parse_coff, reach, ObjIn};
use crate::{checked_root::emit::Selected, NativeObjectCache, PeRuntimeSections, WindowsSubsystem};
use sha2::{Digest, Sha256};
use std::path::Path;
use wang_core::driver::CheckedNativeSource;

mod assets;
mod closure;
mod tests;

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

// These are independent, trusted measurements from the native build
// receipt. Never infer either expected hash from the candidate object.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Ordinary,
    Ledger,
    LedgerCancel,
    LedgerAbort,
}

struct Pins {
    kind: EntryKind,
    entry: Hash,
    stack: Hash,
}

// Distinct types: a link receipt (includes generated code) does NOT
// authorize a persistent lookup. No image-backed cache => no cache key.
#[derive(Debug, PartialEq, Eq)]
struct LinkDigest(Hash);
#[derive(Debug, PartialEq, Eq)]
struct CacheIdentity(Hash);

struct Verified<'a> {
    code: Vec<u8>,
    runtime: [&'a [u8]; 5],
    digest: LinkDigest,
    cache: Option<CacheIdentity>,
    closure: closure::Evidence,
}

fn target() -> Result<(), String> {
    if !crate::native_object_cache_supported(false, None)
        || std::env::var_os("WANG_AOT_RELOC").is_some()
    {
        return Err("checked FS requires the Win64 self-link console/relocatable target".into());
    }
    Ok(())
}

fn order<'a>(code: &'a [u8], [fs, stack, types, sync, log]: [&'a [u8]; 5]) -> [&'a [u8]; 6] {
    [code, fs, stack, types, sync, log]
}

fn pair<'a>(
    source: &CheckedNativeSource,
    cache: Option<&NativeObjectCache>,
    pins: &Pins,
    runtime: [&'a [u8]; 5],
) -> Result<Verified<'a>, String> {
    target()?;
    if pins.kind != EntryKind::Ordinary && cache.is_some() {
        return Err("private ledger is uncached".into());
    }
    let mut h = Sha256::new();
    field(&mut h, b"Wang/Win64/Console/FS/ENTRY_V1/AMD64/ASLR/no-plugins");
    let (selected, base) = Selected::from_source(
        source, cache, pins.kind == EntryKind::LedgerAbort, |v| field(&mut h, v),
    )?;
    assets::authenticate(pins, runtime, &mut h)?;
    let cache = base.map(|compiler| {
        let mut input = h.clone();
        field(&mut input, b"checked-root/compiler-cache-identity/1");
        field(&mut input, &compiler);
        CacheIdentity(input.finalize().into())
    });

    // Emit, check exact roles/80B/relocations, then ask the real linker
    // which support actually survives. The code cannot come from a caller.
    let code = selected.emit()?;
    let closure = closure::preflight(&order(&code, runtime))?;
    field(&mut h, b"checked-root/verified-link-input/1");
    assets::bind(&mut h, ROLES[CODE], &code);
    Ok(Verified {
        code, runtime, cache, closure, digest: LinkDigest(h.finalize().into()),
    })
}

impl Verified<'_> {
    // No lookup, implicit companion selection, path reread, or mutation
    // between the checked byte set and the ordinary linker's own GC.
    fn link(self, output: &Path) -> Result<PeRuntimeSections, String> {
        target()?;
        if !matches!(output.try_exists(), Ok(false)) {
            return Err("checked FS requires a fresh output".into());
        }
        link_pe32plus(&order(&self.code, self.runtime), output, WindowsSubsystem::Console)
            .map_err(|e| e.to_string())
    }
}
