//! Reproduce an ordinary archive from an explicitly selected local project.
//! Only the reference graph enters the compiler. The candidate is an opaque
//! byte stream: not a source, permission list, path list or execution target.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{encode_header, ordinary_header, ArchiveTarget};
use crate::{driver, loader, manifest::Project, source::render_diagnostics};

#[derive(Debug, Serialize)]
pub struct Artifact {
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
pub struct Input {
    /// Relative transport name, not a durable package ID or filesystem path.
    pub name: String,
    pub sha256: String,
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub package: String,
    pub package_version: Option<String>,
    pub compiler_version: String,
    pub target: String,
    pub abi: u32,
    pub entry: String,
    pub inputs: Vec<Input>,
    pub expected: Artifact,
    pub candidate: Artifact,
    /// Zero-based byte index; a strict prefix differs at the shorter length.
    pub first_difference: Option<u64>,
}

fn digest(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

// Track the first unequal byte, but finish the candidate hash. A short read
// isn't EOF. Limit even a concurrently extended input to its initial size + 1.
fn compare_bytes(file: File, expected: &[u8]) -> io::Result<(Artifact, Option<u64>)> {
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::Error::other("expected a regular candidate file"));
    }
    let mut input = file.take(meta.len().saturating_add(1));
    let mut buffer = [0u8; 16 * 1024];
    let mut hash = Sha256::new();
    let mut bytes = 0u64;
    let mut first = None;
    loop {
        let count = match input.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        };
        let chunk = &buffer[..count];
        hash.update(chunk);
        if first.is_none() {
            // Until a difference is found, bytes cannot exceed expected.len().
            let remaining = &expected[bytes as usize..];
            let common = remaining.len().min(count);
            if remaining[..common] != chunk[..common] {
                first = remaining.iter().zip(chunk).position(|(a, b)| a != b)
                    .map(|i| bytes + i as u64);
            } else if common < count {
                first = Some(bytes + common as u64);
            }
        }
        bytes += count as u64;
    }
    if bytes != meta.len() || input.get_ref().metadata()?.len() != bytes {
        return Err(io::Error::other("candidate size changed while reading"));
    }
    if first.is_none() && bytes < expected.len() as u64 {
        first = Some(bytes);
    }
    Ok((Artifact { bytes, sha256: hex::encode(hash.finalize()) }, first))
}

/// Compare against the ordinary, non-provenance encoder. Never invoke build
/// hooks, fetch or repair a checkout, write an output, or decode the candidate.
/// A completed comparison may report different bytes. Errors mean unverified.
pub fn compare_local(
    archive: &Path,
    source: &Path,
    target: ArchiveTarget,
    profile: Option<&str>,
) -> Result<Comparison, String> {
    if target == ArchiveTarget::App || (target != ArchiveTarget::Server && profile.is_some()) {
        return Err("only server libraries support a source profile; app is not a library target".into());
    }
    let project = Project::discover(source)?;
    if project.entry.extension().and_then(|v| v.to_str()) != Some("wang") {
        return Err("the reference entry must be a .wang source file".into());
    }
    project.validate_profile(profile)?;
    let build = loader::load_local(&project, profile)
        .and_then(|loaded| driver::check_loaded(&project, profile, loaded))
        .map_err(|errors| render_diagnostics(&errors))?;
    let header = ordinary_header(&build, target)?;
    let expected = encode_header(&header)?;
    let failure = |err: io::Error| format!("cannot compare {}: {err}", archive.display());
    if !fs::symlink_metadata(archive).map_err(failure)?.is_file() {
        return Err("candidate must be a regular file, not a directory or symbolic link".into());
    }
    let file = File::open(archive).map_err(failure)?;
    let (candidate, first_difference) = compare_bytes(file, &expected).map_err(failure)?;
    let mut inputs: Vec<_> = header.files.into_iter().map(|file| Input {
        name: file.name,
        sha256: digest(file.source.as_bytes()),
    }).collect();
    inputs.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Comparison {
        package: header.name,
        package_version: header.package_version,
        compiler_version: header.version,
        target: header.target,
        abi: header.abi,
        entry: header.entry,
        inputs,
        expected: Artifact { bytes: expected.len() as u64, sha256: digest(&expected) },
        candidate,
        first_difference,
    })
}
