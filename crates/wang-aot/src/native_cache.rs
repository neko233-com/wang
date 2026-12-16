//! Versioned single-slot cache for Wang's own compiled object, never the image.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use cranelift_module::Module;
use object::Object;
use sha2::{Digest, Sha256};
use wang_core::driver::CheckedNativeSource;

use super::{AotCompiler, MetadataEvidence};

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
mod windows;
#[cfg(all(test, target_arch = "x86_64"))]
mod tests;

const TAG: &[u8] = b"WangNativeObjectV1\0";
const MAX_OBJECT: usize = 16 * 1024 * 1024;
const MAX_EVIDENCE: usize = 256 * 1024;
const MAX_PROTECTED: usize = MAX_OBJECT + MAX_EVIDENCE + 4096;

/// Unforgeable via the public API: constructed only from the OS-known profile
/// and the running compiler image, not from the project or arbitrary paths.
pub struct NativeObjectCache {
    store: Box<dyn Store>,
}

impl NativeObjectCache {
    /// Call before running project lifecycle hooks. Unavailable means compile
    /// normally. This never reads a path configured by the repository.
    pub fn open_current() -> Option<Self> {
        #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
        {
            let store = windows::open_current()?;
            Some(Self { store: Box::new(store) })
        }
        #[cfg(not(all(windows, target_arch = "x86_64", target_env = "msvc")))]
        None
    }
}

pub(super) type Product = (Vec<u8>, String, MetadataEvidence);
pub(super) type Key = [u8; 32];

pub(super) trait Store {
    fn image(&self) -> &Key;
    fn load(&self, key: &Key) -> Option<Product>;
    fn save(&self, key: &Key, object: &[u8], metadata: &MetadataEvidence);
}

pub(super) fn store(cache: &NativeObjectCache) -> &dyn Store {
    cache.store.as_ref()
}

/// The initial support check is only a preflight. Bind both lookup and
/// publication to the compiler's actual lane, without rereading overrides.
/// Identity is local to this invocation; equivalent fresh checks still key alike.
pub(super) fn admitted(
    source: &CheckedNativeSource, build: &wang_core::driver::Build,
    compiler: &AotCompiler<'_>, plugins: bool,
) -> bool {
    compiler.self_link_win64 && !plugins && compiler.module.isa().flags().enable_verifier()
        && std::ptr::eq(source.build(), build)
        && std::ptr::eq(compiler.program, build.program.as_ref())
}

pub(super) fn key(
    store: &dyn Store, origin: &CheckedNativeSource, compiler: &AotCompiler<'_>,
) -> Key {
    let mut input = Sha256::new();
    let mut field = |bytes: &[u8]| {
        input.update((bytes.len() as u64).to_le_bytes());
        input.update(bytes);
    };
    field(TAG);
    field(b"native-bin-self-link-without-plugins");
    field(store.image());
    field(origin.fingerprint());
    if let Some(plan) = &compiler.root_plan {
        plan.bind_compat_cache(&mut field);
    }
    let isa = compiler.module.isa();
    field(isa.triple().to_string().as_bytes());
    field(format!("{:?}", compiler.call_conv).as_bytes());
    field(&[compiler.module.target_config().pointer_bits()]);
    // The compiled-in backend flags include PIC, optimization, verifier and
    // host CPU features, even though the target triple alone is unchanged.
    let mut settings: Vec<_> = isa.flags().iter().chain(isa.isa_flags()).collect();
    settings.sort_unstable_by(|a, b| a.name.cmp(b.name));
    field(&(settings.len() as u64).to_le_bytes());
    for flag in settings { field(flag.to_string().as_bytes()); }
    let mut prune: Vec<_> = compiler.pruned_names.iter().collect();
    prune.sort_unstable();
    field(&(prune.len() as u64).to_le_bytes());
    for name in prune { field(name.as_bytes()); }
    // Exact keys, in their own domain. The origin already binds source,
    // owners, aliases, import edges, policy and every consumed lock snapshot.
    if !compiler.pruned_packages.is_empty() {
        field(b"checked-root-package-pruning-v1");
        field(&(compiler.pruned_packages.len() as u64).to_le_bytes());
        for key in &compiler.pruned_packages { field(key.as_bytes()); }
    }
    input.finalize().into()
}

pub(super) fn get_or_codegen(
    entry: Option<(&dyn Store, &Key)>,
    codegen: impl FnOnce() -> Result<Product, String>,
) -> Result<(Product, bool), String> {
    if let Some(hit) = entry.and_then(|(store, key)| store.load(key)) {
        return Ok((hit, true));
    }
    codegen().map(|product| (product, false))
}

fn encode(key: &Key, object: &[u8], evidence: &MetadataEvidence) -> Option<Vec<u8>> {
    if object.len() > MAX_OBJECT { return None; }
    let evidence = serde_json::to_vec(evidence).ok()?;
    if evidence.len() > MAX_EVIDENCE { return None; }
    let mut data = Vec::with_capacity(TAG.len() + key.len() + 4 + evidence.len() + object.len() + 32);
    data.extend_from_slice(TAG);
    data.extend_from_slice(key);
    data.extend_from_slice(&(evidence.len() as u32).to_le_bytes());
    data.extend_from_slice(&evidence);
    data.extend_from_slice(object);
    let checksum = Sha256::digest(&data);
    data.extend_from_slice(&checksum);
    Some(data)
}

fn decode(key: &Key, data: &[u8]) -> Option<Product> {
    let (data, checksum) = data.split_at_checked(data.len().checked_sub(32)?)?;
    let tagged = data.strip_prefix(TAG)?.strip_prefix(key)?;
    let (size, payload) = tagged.split_at_checked(4)?;
    let size = u32::from_le_bytes(size.try_into().ok()?) as usize;
    let (evidence, object) = payload.split_at_checked(size)?;
    if size > MAX_EVIDENCE || object.len() > MAX_OBJECT
        || Sha256::digest(data).as_slice() != checksum
    {
        return None;
    }
    let parsed = object::File::parse(object).ok()?;
    if parsed.format() != object::BinaryFormat::Coff
        || parsed.kind() != object::ObjectKind::Relocatable
        || parsed.architecture() != object::Architecture::X86_64
    {
        return None;
    }
    Some((object.to_vec(), String::new(), serde_json::from_slice(evidence).ok()?))
}

trait Protector {
    fn protect(&self, plaintext: &[u8]) -> Option<Vec<u8>>;
    fn unprotect(&self, ciphertext: &[u8]) -> Option<Vec<u8>>;
}

struct FilesystemStore<P> {
    directory: PathBuf,
    image: Key,
    protector: P,
}

impl<P: Protector> Store for FilesystemStore<P> {
    fn image(&self) -> &Key {
        &self.image
    }

    fn load(&self, key: &Key) -> Option<Product> {
        let path = self.directory.join("object-v1");
        let mut options = OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // Open the final component without following reparse points.
            options.custom_flags(0x0020_0000);
        }
        let file = options.open(path).ok()?;
        let metadata = file.metadata().ok()?;
        if !metadata.is_file() || is_reparse(&metadata) || metadata.len() > MAX_PROTECTED as u64 {
            return None;
        }
        let mut blob = Vec::new();
        file.take(MAX_PROTECTED as u64 + 1).read_to_end(&mut blob).ok()?;
        if blob.len() > MAX_PROTECTED { return None; }
        let data = self.protector.unprotect(&blob)?;
        if data.len() > MAX_PROTECTED { return None; }
        decode(key, &data)
    }

    fn save(&self, key: &Key, object: &[u8], evidence: &MetadataEvidence) {
        let Some(data) = encode(key, object, evidence) else { return };
        let Some(blob) = self.protector.protect(&data) else { return };
        if blob.len() <= MAX_PROTECTED {
            let _ = publish(&self.directory, &blob);
        }
    }
}

fn is_reparse(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        return metadata.file_attributes() & 0x400 != 0;
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}

fn publish(directory: &Path, bytes: &[u8]) -> io::Result<()> {
    // A fixed number of exclusively created staging files bounds disk use,
    // even across contention or process failure. Ignore incomplete stages.
    for index in 0..4 {
        let stage = directory.join(format!("object-v1.stage-{index}"));
        let mut file: File = match OpenOptions::new().write(true).create_new(true).open(&stage) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        };
        let result = file.write_all(bytes).and_then(|_| file.sync_all());
        drop(file);
        let result = result.and_then(|_| fs::rename(&stage, directory.join("object-v1")));
        if result.is_err() { let _ = fs::remove_file(&stage); }
        return result;
    }
    Ok(())
}
