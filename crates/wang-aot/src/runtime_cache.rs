use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::AotError;

fn receipt_for(object: &Path) -> PathBuf {
    let mut name = object.file_name().unwrap_or_default().to_os_string();
    name.push(".sha256");
    object.with_file_name(name)
}

fn fingerprint(path: &Path) -> io::Result<String> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a nonempty object",
        ));
    }
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let used = file.read(&mut buffer)?;
        if used == 0 {
            break;
        }
        hash.update(&buffer[..used]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn reusable(object: &Path) -> bool {
    let path = receipt_for(object);
    let Ok(metadata) = fs::symlink_metadata(&path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() != 64 {
        return false;
    }
    let Ok(receipt) = fs::read_to_string(path) else {
        return false;
    };
    fingerprint(object).is_ok_and(|digest| digest == receipt)
}

struct Stage(PathBuf);

impl Stage {
    fn reserve(parent: &Path) -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..64 {
            let slot = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(".runtime-stage-{}-{slot}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no free runtime cache stage",
        ))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        for name in [
            "runtime.c",
            "runtime.o",
            "runtime.obj",
            "runtime.build.bat",
            "digest",
        ] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

/// The old receipt is not authoritative during replacement. A missing or
/// stale receipt is always a cache miss, never permission to link bad bytes.
pub(super) fn materialize(
    object: &Path,
    source: &str,
    compile: impl FnOnce(&Path, &Path) -> Result<(), AotError>,
) -> Result<(), AotError> {
    if reusable(object) {
        return Ok(());
    }
    let fail = |stage, error| {
        AotError::config(format!(
            "cannot {stage} AOT runtime cache for {}: {error}",
            object.display()
        ))
    };
    let parent = object.parent().unwrap_or_else(|| Path::new("."));
    let stage = Stage::reserve(parent).map_err(|e| fail("reserve", e))?;
    let input = stage.0.join("runtime.c");
    let output = stage
        .0
        .join(if object.extension().is_some_and(|ext| ext == "obj") {
            "runtime.obj"
        } else {
            "runtime.o"
        });
    let receipt = stage.0.join("digest");
    fs::write(&input, source).map_err(|e| fail("write source into", e))?;
    compile(&input, &output)?;
    let digest = fingerprint(&output).map_err(|e| fail("validate", e))?;
    fs::write(&receipt, digest).map_err(|e| fail("write receipt for", e))?;
    fs::rename(&output, object).map_err(|e| fail("publish object to", e))?;
    fs::rename(&receipt, receipt_for(object)).map_err(|e| fail("publish receipt for", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn clean_case() -> Stage {
        Stage::reserve(&std::env::temp_dir()).unwrap()
    }

    #[test]
    fn missing_receipt_and_same_length_corruption_rebuild_but_warm_cache_does_not() {
        let case = clean_case();
        let object = case.0.join("runtime.obj");
        let builds = Cell::new(0);
        let compile = |input: &Path, output: &Path| {
            assert_eq!(fs::read_to_string(input).unwrap(), "fixture C input");
            builds.set(builds.get() + 1);
            fs::write(output, b"stable fixture").unwrap();
            Ok(())
        };
        fs::write(&object, b"legacy fixture").unwrap();
        materialize(&object, "fixture C input", compile).unwrap();
        assert_eq!(builds.get(), 1);
        materialize(&object, "fixture C input", compile).unwrap();
        assert_eq!(builds.get(), 1);
        fs::write(&object, b"broken fixture").unwrap();
        materialize(&object, "fixture C input", compile).unwrap();
        assert_eq!(builds.get(), 2);
        assert_eq!(fs::read(&object).unwrap(), b"stable fixture");
        assert!(reusable(&object));
        fs::remove_file(receipt_for(&object)).unwrap();
    }

    #[test]
    fn failed_compiler_never_publishes_its_partial_object() {
        let case = clean_case();
        let object = case.0.join("runtime.obj");
        fs::write(&object, b"previous artifact").unwrap();
        let result = materialize(&object, "fixture C input", |_, output| {
            fs::write(output, b"partial artifact").unwrap();
            Err(AotError::config("fixture compiler failure"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&object).unwrap(), b"previous artifact");
        assert_eq!(fs::read_dir(&case.0).unwrap().count(), 1);
        assert!(!reusable(&object));
    }
}
