//! Self-contained binary bundles for `wang build-bin`.
//!
//! The output is the current Wang runtime executable followed by a `.wanglib`
//! payload and a fixed trailer. No C++ compiler or wang2cpp is involved; the
//! runtime detects its own trailer at startup and executes the embedded
//! program. The program still runs on the interpreter, so `build-cpp` remains
//! the native-performance backend.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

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

/// Copy `runtime` to `out`, then append `payload` and the trailer.
pub fn write_bundle(runtime: &Path, payload: &[u8], out: &Path) -> Result<u64, String> {
    if runtime == out {
        return Err("build-bin output must differ from the running runtime".to_string());
    }
    if let Some(parent) = out.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {}", parent.display(), e))?;
    }
    let temporary = out.with_extension("wangbin.tmp");
    {
        let mut source =
            File::open(runtime).map_err(|e| format!("cannot read {}: {}", runtime.display(), e))?;
        let mut target = File::create(&temporary)
            .map_err(|e| format!("cannot create {}: {}", temporary.display(), e))?;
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
        target
            .sync_all()
            .map_err(|e| format!("cannot flush bundle: {}", e))?;
    }
    fs::rename(&temporary, out)
        .map_err(|e| format!("cannot replace {}: {}", out.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(runtime)
            .map_err(|e| format!("cannot stat {}: {}", runtime.display(), e))?
            .permissions()
            .mode()
            & 0o7777;
        let mut permissions = fs::metadata(out)
            .map_err(|e| format!("cannot stat {}: {}", out.display(), e))?
            .permissions();
        permissions.set_mode(mode);
        fs::set_permissions(out, permissions)
            .map_err(|e| format!("cannot make {} executable: {}", out.display(), e))?;
    }
    let size = fs::metadata(out)
        .map_err(|e| format!("cannot stat {}: {}", out.display(), e))?
        .len();
    Ok(size)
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
        std::env::temp_dir().join(format!("wang-bin-{}-{}-{}", std::process::id(), stamp, name))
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
}
