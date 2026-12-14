use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::Build;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fingerprint {
    Bytes([u8; 32]),
    Unavailable(io::ErrorKind),
}

impl Fingerprint {
    fn read(path: &Path) -> Self {
        Self::read_file(path).unwrap_or_else(|error| Self::Unavailable(error.kind()))
    }

    fn read_file(path: &Path) -> io::Result<Self> {
        if !path.metadata()?.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular watch input"));
        }
        let mut file = File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = [0; 8192];
        loop {
            let count = match file.read(&mut buffer) {
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
        }
        Ok(Self::Bytes(hasher.finalize().into()))
    }
}

/// Disk content observed by a single CLI source-watch loop, not an artifact cache.
#[derive(Debug, Eq, PartialEq)]
pub struct SourceWatchSnapshot(HashMap<PathBuf, Fingerprint>);

impl SourceWatchSnapshot {
    pub fn capture(paths: &[PathBuf]) -> Self {
        Self(paths.iter().map(|path| (path.clone(), Fingerprint::read(path))).collect())
    }

    /// The baseline of a checked build is the exact source bytes that it
    /// consumed, including files newly introduced by an import edit. A disk
    /// sample taken after parsing could otherwise acknowledge unseen edits.
    ///
    /// For previously observed manifest/lock paths keep the *pre-attempt*
    /// sample, so changes during the build remain eligible for another poll.
    pub fn for_build(build: &Build, before: Option<&Self>) -> Self {
        let sources: HashMap<_, _> = build.program.modules.iter()
            .map(|module| (&module.source.path, &module.source.text))
            .collect();
        Self(build.watch_paths.iter().map(|path| {
            let fingerprint = match sources.get(path) {
                Some(text) => Fingerprint::Bytes(Sha256::digest(text.as_bytes()).into()),
                None => Self::previous_or_read(before, path),
            };
            (path.clone(), fingerprint)
        }).collect())
    }

    /// After a failed attempt, retain the pre-attempt readings for any paths
    /// that remain watched; take a first reading only for newly found paths.
    pub fn keep_paths(&self, paths: &[PathBuf]) -> Self {
        Self(paths.iter().map(|path| {
            (path.clone(), Self::previous_or_read(Some(self), path))
        }).collect())
    }

    fn previous_or_read(before: Option<&Self>, path: &Path) -> Fingerprint {
        before.and_then(|snapshot| snapshot.0.get(path).copied())
            .unwrap_or_else(|| Fingerprint::read(path))
    }
}
