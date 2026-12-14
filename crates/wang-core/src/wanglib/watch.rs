//! Content observation for the interpreter CLI, not a package admission policy.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use sha2::{Digest, Sha256};

use super::{open_bytes, LibPackage};

type Fingerprint = [u8; 32];

/// One CLI archive observer; the last observed image is not a VM commit receipt.
pub struct ArchiveWatch {
    observed: Fingerprint,
    read_error: Option<io::ErrorKind>,
}

impl ArchiveWatch {
    /// Record the bytes actually checked at startup, not a later disk sample.
    pub fn open(path: &Path) -> Result<(LibPackage, Self), String> {
        let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let package = decode(path, &bytes)?;
        Ok((package, Self { observed: Sha256::digest(&bytes).into(), read_error: None }))
    }

    /// Observe one poll, without rechecking or publishing identical images.
    pub fn poll(&mut self, path: &Path) -> Result<Option<LibPackage>, String> {
        let image = match self.read_changed(path) {
            Ok(image) => {
                self.read_error = None;
                image
            }
            Err(error) => {
                let kind = error.kind();
                let previous = self.read_error.replace(kind);
                if kind == io::ErrorKind::NotFound || previous == Some(kind) {
                    return Ok(None);
                }
                return Err(format!("cannot read {}: {error}", path.display()));
            }
        };
        let Some((fingerprint, bytes)) = image else {
            return Ok(None);
        };
        // A checked or rejected image is still the image observed. An
        // unavailable file never replaces this observation.
        self.observed = fingerprint;
        decode(path, &bytes).map(Some)
    }

    fn read_changed(&self, path: &Path) -> io::Result<Option<(Fingerprint, Vec<u8>)>> {
        if !fs::metadata(path)?.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular archive file"));
        }
        read_changed_image(&mut File::open(path)?, self.observed)
    }
}

fn decode(path: &Path, bytes: &[u8]) -> Result<LibPackage, String> {
    open_bytes(bytes).map_err(|error| format!("{}: {error}", path.display()))
}

fn read_changed_image(
    file: &mut (impl Read + Seek),
    observed: Fingerprint,
) -> io::Result<Option<(Fingerprint, Vec<u8>)>> {
    let mut hash = Sha256::new();
    let mut chunk = [0; 8192];
    loop {
        let count = match file.read(&mut chunk) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if count == 0 {
            break;
        }
        hash.update(&chunk[..count]);
    }
    if Fingerprint::from(hash.finalize()) == observed {
        return Ok(None);
    }

    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    // An in-place writer can change the opened file after sampling. The
    // immutable bytes that will actually be decoded determine the identity.
    let fingerprint = Sha256::digest(&bytes).into();
    Ok((fingerprint != observed).then_some((fingerprint, bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct ChangedAtRewind(Cursor<&'static [u8]>, &'static [u8]);

    impl Read for ChangedAtRewind {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.0.read(buffer)
        }
    }

    impl Seek for ChangedAtRewind {
        fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
            self.0 = Cursor::new(self.1);
            self.0.seek(position)
        }
    }

    #[test]
    fn identity_is_of_the_bytes_passed_to_the_decoder() {
        let old = Sha256::digest(b"current").into();
        let mut same = ChangedAtRewind(Cursor::new(b"sampled"), b"current");
        assert!(read_changed_image(&mut same, old).unwrap().is_none());

        let mut different = ChangedAtRewind(Cursor::new(b"sampled"), b"later");
        let (digest, bytes) = read_changed_image(&mut different, old).unwrap().unwrap();
        assert_eq!(bytes, b"later");
        assert_eq!(digest, Fingerprint::from(Sha256::digest(b"later")));
    }
}
