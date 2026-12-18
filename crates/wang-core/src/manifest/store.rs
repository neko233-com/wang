//! Content-only immutable module storage. An exact tree hash is not an origin
//! grant, a project declaration, version evidence or permission to load code.
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fmt, io::{self, Read, Write}};

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
mod windows;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) use windows::explicit_selector::read as read_explicit_derive_selector;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) use windows::bundle_export::{RangeBundleFrame, SourceBundleFrame};
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) use windows::{BeginTreePublish, HeldModuleTree, HeldRangeInputs, StoreNamespace, StoreRootConfig, TreePublishLease};
#[cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) use windows::assert_range_index_selects_only_manifest;

const MAGIC: &[u8; 8] = b"WANGTR01";
const MAX_FILES: usize = 512;
const MAX_PATH: usize = 240;
const MAX_HEADER: usize = 10 + MAX_FILES * (2 + MAX_PATH + 8 + 32);
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_CONTENT_BYTES: u64 = 64 * 1024 * 1024;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) const MAX_BUNDLE_BYTES: u64 = MAX_HEADER as u64 + MAX_CONTENT_BYTES;
const MAX_DIRECTORIES: usize = 256;
const BUFFER: usize = 64 * 1024;

fn invalid(message: &'static str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, message) }

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ContentId([u8; 32]);

impl ContentId {
    pub(crate) fn parse(text: &str) -> io::Result<Self> {
        let mut bytes = [0u8; 32];
        if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            return Err(invalid("expected a lowercase SHA-256 module tree ID"));
        }
        hex::decode_to_slice(text, &mut bytes).map_err(|_| invalid("invalid module tree ID"))?;
        Ok(Self(bytes))
    }

    pub(crate) fn as_bytes(&self) -> &[u8; 32] { &self.0 }
}

impl fmt::Display for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}", hex::encode(self.0)) }
}

#[derive(Clone, Debug)]
pub(crate) struct ModuleTreeEntry {
    pub(crate) path: String,
    pub(crate) len: u64,
    pub(crate) sha256: [u8; 32],
}

#[derive(Clone)]
pub(crate) struct ModuleTreeManifest {
    header: Vec<u8>,
    id: ContentId,
    files: Vec<ModuleTreeEntry>,
}

fn validate_path(path: &str, len: u64) -> io::Result<()> {
    let portable = |part: &str| {
        !part.is_empty() && part.len() <= 96 && !part.starts_with('.') && !part.ends_with('.')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && {
                let stem = part.split('.').next().unwrap_or_default().to_ascii_lowercase();
                !matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
                    && !stem.strip_prefix("com").or_else(|| stem.strip_prefix("lpt"))
                        .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
            }
    };
    let top_manifest = path == "wang.toml";
    if path.is_empty() || path.len() > MAX_PATH || path.split('/').count() > 16
        || !path.split('/').all(portable)
        || !(top_manifest || path.ends_with(".wang"))
        || len > if top_manifest { MAX_MANIFEST_BYTES } else { MAX_FILE_BYTES }
    {
        return Err(invalid("unsupported portable relative module tree member or length"));
    }
    Ok(())
}

impl ModuleTreeManifest {
    /// Rows already follow strict bytewise path order, matching the byte
    /// stream order. Refuse ambiguous case and file/directory aliases.
    pub(crate) fn from_ordered(entries: Vec<ModuleTreeEntry>) -> io::Result<Self> {
        if entries.is_empty() || entries.len() > MAX_FILES {
            return Err(invalid("module tree file count outside local store bound"));
        }
        let mut header = MAGIC.to_vec();
        header.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        let mut total = 0u64;
        let mut prefixes = BTreeMap::new();
        let mut previous: Option<&str> = None;
        let mut have_manifest = false;
        let mut have_source = false;
        for entry in &entries {
            let path = entry.path.as_str();
            validate_path(path, entry.len)?;
            if previous.is_some_and(|prior| prior >= path) {
                return Err(invalid("unordered or duplicate module tree path"));
            }
            previous = Some(path);
            for (prefix, is_file) in path.match_indices('/').map(|(at, _)| (&path[..at], false))
                .chain(std::iter::once((path, true)))
            {
                if prefixes.insert(prefix.to_ascii_lowercase(), (prefix, is_file))
                    .is_some_and(|previous| previous != (prefix, is_file))
                {
                    return Err(invalid("ambiguous case or file/directory module path"));
                }
            }
            have_manifest |= path == "wang.toml";
            have_source |= path.ends_with(".wang");
            total = total.checked_add(entry.len).filter(|&size| size <= MAX_CONTENT_BYTES)
                .ok_or_else(|| invalid("module tree byte budget exceeded"))?;
            header.extend_from_slice(&(path.len() as u16).to_le_bytes());
            header.extend_from_slice(path.as_bytes());
            header.extend_from_slice(&entry.len.to_le_bytes());
            header.extend_from_slice(&entry.sha256);
        }
        if !have_manifest || !have_source || header.len() > MAX_HEADER {
            return Err(invalid("module tree requires a direct manifest and Wang source"));
        }
        if prefixes.values().filter(|(_, is_file)| !is_file).count() > MAX_DIRECTORIES {
            return Err(invalid("module tree directory budget exceeded"));
        }
        let id = ContentId(Sha256::digest(&header).into());
        Ok(Self { header, id, files: entries })
    }

    pub(crate) fn content_id(&self) -> ContentId { self.id }

    pub(crate) fn canonical_bytes(&self) -> &[u8] { &self.header }

    pub(crate) fn parse_header(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > MAX_HEADER { return Err(invalid("oversized module tree header")); }
        let mut stream = bytes;
        let tree = Self::read_header(&mut stream)?;
        if !stream.is_empty() || bytes != tree.canonical_bytes() {
            return Err(invalid("noncanonical module tree header"));
        }
        Ok(tree)
    }

    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn payload_len(&self) -> u64 {
        // Construction enforces the complete checked content byte budget.
        self.files.iter().map(|entry| entry.len).sum()
    }

    /// Check a complete ordinary export payload without opening any output.
    /// The caller owns the independently pinned ID and actual EOF/custody.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn verify_ordinary_payload(
        &self, source: &mut impl Read,
    ) -> Result<(), super::ModuleVerifyError> {
        use super::ModuleVerifyError as Error;
        let [first, second] = self.files.as_slice() else { return Err(Error::Role); };
        let entry = match (first.path.as_str(), second.path.as_str()) {
            ("wang.toml", name) | (name, "wang.toml") if name.ends_with(".wang") => name,
            _ => return Err(Error::Role),
        };
        // The canonical index has already bounded the manifest at 64 KiB.
        // Only that member is retained; every byte of each member is hashed
        // with the same exact-copy implementation as store publication.
        let mut manifest = Vec::new();
        let mut scratch = [0; BUFFER];
        for file in &self.files {
            let result = if file.path == "wang.toml" {
                copy_exact(source, &mut manifest, file.len, &file.sha256, &mut scratch)
            } else {
                copy_exact(source, &mut io::sink(), file.len, &file.sha256, &mut scratch)
            };
            result.map_err(|_| Error::Payload)?;
        }
        let found = windows::bundle_export::verified_ordinary_entry(&manifest).map_err(|_| Error::Role)?;
        if found != entry { return Err(Error::Role); }
        Ok(())
    }

    /// Read one bounded canonical prefix, leaving the reader at payload.
    pub(crate) fn read_header(input: &mut impl Read) -> io::Result<Self> {
        fn read<const N: usize>(input: &mut impl Read) -> io::Result<[u8; N]> {
            let mut bytes = [0u8; N];
            input.read_exact(&mut bytes)?;
            Ok(bytes)
        }
        if &read::<8>(input)? != MAGIC { return Err(invalid("unknown module tree format")); }
        let count = usize::from(u16::from_le_bytes(read(input)?));
        if count == 0 || count > MAX_FILES { return Err(invalid("invalid module tree file count")); }
        let mut rows = Vec::with_capacity(count);
        let mut name = [0; MAX_PATH];
        for _ in 0..count {
            let size = usize::from(u16::from_le_bytes(read(input)?));
            if size == 0 || size > MAX_PATH { return Err(invalid("invalid module tree path length")); }
            input.read_exact(&mut name[..size])?;
            let path = std::str::from_utf8(&name[..size]).map_err(|_| invalid("invalid module tree path encoding"))?;
            let len = u64::from_le_bytes(read(input)?);
            let sha256 = read(input)?;
            rows.push(ModuleTreeEntry { path: path.to_owned(), len, sha256 });
        }
        Self::from_ordered(rows)
    }
}

fn copy_exact(src: &mut impl Read, dst: &mut impl Write, len: u64, digest: &[u8; 32],
    scratch: &mut [u8; BUFFER],
) -> io::Result<()> {
    let mut remain = len;
    let mut hash = Sha256::new();
    while remain != 0 {
        let size = remain.min(BUFFER as u64) as usize;
        let buffer = &mut scratch[..size];
        src.read_exact(buffer)?;
        hash.update(&*buffer);
        dst.write_all(buffer)?;
        remain -= size as u64;
    }
    if <[u8; 32]>::from(hash.finalize()) != *digest {
        return Err(invalid("module tree member digest disagrees"));
    }
    Ok(())
}
