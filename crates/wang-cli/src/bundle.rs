//! Self-contained binary bundles for `wang build-bin`.
//!
//! The output is the current Wang runtime executable followed by a `.wanglib`
//! payload and a fixed trailer. No C/C++ compiler, linker, wang2cpp or any
//! sibling runtime file is involved: the bundle only reads `current_exe()`
//! at startup. The runtime detects its own trailer and executes the embedded
//! program on the interpreter, so `build-cpp` / the Cranelift native path
//! remain the native-performance backends.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

const MAGIC: &[u8; 16] = b"WANGBIN\x01\0\0\0\0\0\0\0\0";
const LENGTH_SIZE: u64 = 8;
const TRAILER_SIZE: u64 = LENGTH_SIZE + 16;

/// Return the embedded `.wanglib` payload when this executable is a bundle.
/// `Ok(None)` means this is a plain runtime; a malformed trailer is an error so
/// a damaged bundle cannot silently fall back to CLI behavior.
pub fn embedded_payload() -> Result<Option<Vec<u8>>, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("cannot locate the running executable: {}", e))?;
    read_payload(&exe).map_err(|error| format!("invalid embedded payload: {}", error))
}

fn create_staging(out: &Path) -> io::Result<(PathBuf, File)> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    for _ in 0..64 {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = out.with_file_name(format!(".wangbin-{}-{}.tmp", std::process::id(), id));
        if path == out {
            continue;
        }
        match File::create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free bundle staging path"))
}

/// Copy `runtime` to `out`, then append `payload` and the trailer.
pub fn write_bundle(runtime: &Path, payload: &[u8], out: &Path) -> Result<u64, String> {
    if runtime == out {
        return Err("build-bin output must differ from the running runtime".to_string());
    }
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {}", parent.display(), e))?;
    }
    let mut source =
        File::open(runtime).map_err(|e| format!("cannot read {}: {}", runtime.display(), e))?;
    let (temporary, mut target) = create_staging(out)
        .map_err(|e| format!("cannot stage {}: {}", out.display(), e))?;
    let result = (|| {
        io::copy(&mut source, &mut target)
            .map_err(|e| format!("cannot copy runtime: {}", e))?;
        target
            .write_all(payload)
            .map_err(|e| format!("cannot append payload: {}", e))?;
        target
            .write_all(&(payload.len() as u64).to_le_bytes())
            .map_err(|e| format!("cannot write payload length: {}", e))?;
        target
            .write_all(MAGIC)
            .map_err(|e| format!("cannot write bundle magic: {}", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = source.metadata()
                .map_err(|e| format!("cannot stat {}: {}", runtime.display(), e))?
                .permissions().mode() & 0o777;
            target.set_permissions(fs::Permissions::from_mode(mode))
                .map_err(|e| format!("cannot make {} executable: {}", out.display(), e))?;
        }
        target
            .sync_all()
            .map_err(|e| format!("cannot flush bundle: {}", e))?;
        let size = target.metadata().map_err(|e| format!("cannot stat bundle: {}", e))?.len();
        drop(target);
        fs::rename(&temporary, out)
            .map_err(|e| format!("cannot replace {}: {}", out.display(), e))?;
        Ok(size)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn read_payload(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let mut file =
        File::open(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    let total = file
        .metadata()
        .map_err(|e| format!("cannot stat {}: {}", path.display(), e))?
        .len();
    if total < TRAILER_SIZE {
        return Ok(None);
    }
    file.seek(SeekFrom::End(-(TRAILER_SIZE as i64)))
        .map_err(|e| format!("cannot seek trailer: {}", e))?;
    let mut length_bytes = [0u8; 8];
    file.read_exact(&mut length_bytes)
        .map_err(|e| format!("cannot read payload length: {}", e))?;
    let mut magic = [0u8; 16];
    file.read_exact(&mut magic)
        .map_err(|e| format!("cannot read bundle magic: {}", e))?;
    if &magic != MAGIC {
        return Ok(None);
    }
    let payload_len = u64::from_le_bytes(length_bytes);
    let available = total - TRAILER_SIZE;
    if payload_len == 0 || payload_len > available {
        return Err(format!(
            "payload length {} exceeds executable payload area {}",
            payload_len, available
        ));
    }
    let payload_len =
        usize::try_from(payload_len).map_err(|_| "payload length does not fit usize".to_string())?;
    file.seek(SeekFrom::Start(available - payload_len as u64))
        .map_err(|e| format!("cannot seek payload: {}", e))?;
    let mut payload = vec![0u8; payload_len];
    file.read_exact(&mut payload)
        .map_err(|e| format!("cannot read payload: {}", e))?;
    Ok(Some(payload))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(name: &str) -> std::path::PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("wang-bin-{}-{stamp}-{id}-{name}", std::process::id()))
    }

    #[test]
    fn concurrent_bundles_do_not_share_staging_files() {
        let dir = temp_file("parallel");
        fs::create_dir(&dir).unwrap();
        let runtime = dir.join("runtime");
        let sentinel = dir.join("app.wangbin.tmp");
        fs::write(&runtime, b"runtime").unwrap();
        fs::write(&sentinel, b"existing").unwrap();
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for name in ["app.exe", "app.bin"] {
                let (runtime, barrier, out) = (&runtime, &barrier, dir.join(name));
                scope.spawn(move || {
                    barrier.wait();
                    write_bundle(runtime, name.as_bytes(), &out).unwrap();
                });
            }
        });
        for name in ["app.exe", "app.bin"] {
            let path = dir.join(name);
            assert_eq!(read_payload(&path).unwrap().unwrap(), name.as_bytes());
            fs::remove_file(path).unwrap();
        }
        assert_eq!(fs::read(&sentinel).unwrap(), b"existing");
        fs::remove_file(sentinel).unwrap();
        fs::remove_file(runtime).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn failed_replace_removes_only_its_staging_file() {
        let dir = temp_file("failed");
        fs::create_dir(&dir).unwrap();
        let runtime = dir.join("runtime");
        let destination = dir.join("app");
        fs::write(&runtime, b"runtime").unwrap();
        fs::create_dir(&destination).unwrap();
        assert!(write_bundle(&runtime, b"payload", &destination).is_err());
        fs::remove_dir(destination).unwrap();
        fs::remove_file(runtime).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn bundle_trailer_round_trips() {
        let runtime = temp_file("runtime.exe");
        let output = temp_file("app.exe");
        fs::write(&runtime, b"runtime-image").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&runtime, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let payload = b"WANGLIB\x01{\"format\":\"wanglib/1\"}";
        let size = write_bundle(&runtime, payload, &output).unwrap();
        assert!(size > payload.len() as u64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&output).unwrap().permissions().mode();
            assert_ne!(mode & 0o111, 0, "bundle must stay executable");
        }
        let found = read_payload(&output).unwrap().expect("payload");
        assert_eq!(found, payload);
        let _ = fs::remove_file(&runtime);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn plain_runtime_has_no_payload() {
        let runtime = temp_file("plain.exe");
        fs::write(&runtime, b"plain-runtime").unwrap();
        assert!(read_payload(&runtime).unwrap().is_none());
        let _ = fs::remove_file(&runtime);
    }

    #[test]
    fn corrupt_trailer_is_rejected() {
        let runtime = temp_file("corrupt.exe");
        let mut bytes = b"runtime-image".to_vec();
        bytes.extend_from_slice(&0u64.to_le_bytes());
        bytes.extend_from_slice(MAGIC);
        fs::write(&runtime, bytes).unwrap();
        assert!(read_payload(&runtime).is_err());
        let _ = fs::remove_file(&runtime);
    }

    #[test]
    fn binary_payload_round_trips_byte_for_byte() {
        // The payload is an opaque `.wanglib` archive; it may contain NUL
        // bytes and non-UTF8 data. The bundle must preserve every byte.
        let runtime = temp_file("runtime.bin");
        let output = temp_file("app.bin");
        fs::write(&runtime, b"runtime-image").unwrap();
        let payload: Vec<u8> = (0..=255u16).map(|v| (v % 256) as u8).collect();
        write_bundle(&runtime, &payload, &output).unwrap();
        let found = read_payload(&output).unwrap().expect("payload");
        assert_eq!(found, payload);
        let _ = fs::remove_file(&runtime);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn bundle_refuses_to_overwrite_the_runtime_in_place() {
        let runtime = temp_file("same.exe");
        fs::write(&runtime, b"runtime-image").unwrap();
        let result = write_bundle(&runtime, b"payload", &runtime);
        assert!(result.is_err(), "in-place bundle must be rejected");
        let _ = fs::remove_file(&runtime);
    }

    #[test]
    fn zero_length_payload_with_magic_is_rejected() {
        let runtime = temp_file("zero.exe");
        let mut bytes = b"runtime-image".to_vec();
        bytes.extend_from_slice(&0u64.to_le_bytes());
        bytes.extend_from_slice(MAGIC);
        fs::write(&runtime, bytes).unwrap();
        let err = read_payload(&runtime).unwrap_err();
        assert!(err.contains("payload length"), "got: {err}");
        let _ = fs::remove_file(&runtime);
    }

    #[test]
    fn bundling_a_bundle_replaces_the_old_trailer() {
        let runtime = temp_file("runtime.exe");
        let first = temp_file("first.exe");
        let second = temp_file("second.exe");
        fs::write(&runtime, b"runtime-image").unwrap();
        let first_payload = b"first-payload";
        write_bundle(&runtime, first_payload, &first).unwrap();
        let second_payload = b"second-payload-longer";
        write_bundle(&first, second_payload, &second).unwrap();
        let found = read_payload(&second).unwrap().expect("payload");
        assert_eq!(found, second_payload);
        assert!(read_payload(&second).unwrap().unwrap() != first_payload);
        let _ = fs::remove_file(&runtime);
        let _ = fs::remove_file(&first);
        let _ = fs::remove_file(&second);
    }

    #[test]
    fn trailer_alone_is_not_a_bundle() {
        let tiny = temp_file("tiny.exe");
        fs::write(&tiny, &MAGIC[..]).unwrap();
        assert!(read_payload(&tiny).unwrap().is_none());
        let _ = fs::remove_file(&tiny);
    }
}
