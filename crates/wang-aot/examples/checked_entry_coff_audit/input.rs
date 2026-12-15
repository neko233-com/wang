use crate::{Audit, MAX_OBJECT, lower_hex, marker_ok, sha};
use serde::Deserialize;

pub(crate) struct Pair {
    pub(crate) entry: Vec<u8>,
    pub(crate) stack: Vec<u8>,
    pub(crate) marker: String,
    pub(crate) receipt_sha256: String,
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    _held: windows::Trial,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Receipt {
    format: String,
    marker: String,
    entry: Artifact,
    stack: Artifact,
    provisioned: bool,
    approved: bool,
    release_eligible: bool,
}
#[derive(Deserialize)]
struct Artifact {
    sha256: String,
    bytes: usize,
    machine: String,
}

fn read_receipt(b: &[u8], expected: &str) -> Audit<Receipt> {
    if !lower_hex(expected) || sha(b) != expected {
        return Err("wrong_receipt_digest");
    }
    let r: Receipt = serde_json::from_slice(b).map_err(|_| "invalid_receipt")?;
    if r.format != "wang-checked-entry-local-result/1" || r.provisioned || r.approved || r.release_eligible ||
        !marker_ok(&r.marker) || r.entry.sha256 == r.stack.sha256 ||
        [&r.entry, &r.stack].iter().any(|a| !lower_hex(&a.sha256) ||
            !(20..=MAX_OBJECT).contains(&a.bytes) || a.machine != "AMD64-COFF")
    {
        return Err("not_unapproved_trial_receipt");
    }
    Ok(r)
}

#[cfg(not(all(windows, target_arch = "x86_64", target_env = "msvc")))]
pub(crate) fn read_pair() -> Audit<Pair> { Err("requires_windows_x64_msvc") }

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn read_pair() -> Audit<Pair> {
    use std::{env, path::PathBuf};

    let mut args = env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("expected_trial_and_receipt_digest")?);
    let expected = args.next().ok_or("expected_trial_and_receipt_digest")?
        .into_string().map_err(|_| "invalid_receipt_digest")?;
    if args.next().is_some() || !lower_hex(&expected) {
        return Err("expected_trial_and_receipt_digest");
    }
    let held = windows::Trial::open(root)?;
    let (receipt, receipt_id) = held.read("unapproved-result.json", 64 * 1024)?;
    let r = read_receipt(&receipt, &expected)?;
    let (entry, entry_id) = held.read("entry.obj", r.entry.bytes)?;
    let (stack, stack_id) = held.read("stack.obj", r.stack.bytes)?;
    if entry.len() != r.entry.bytes || stack.len() != r.stack.bytes ||
        sha(&entry) != r.entry.sha256 || sha(&stack) != r.stack.sha256 ||
        entry_id == stack_id || receipt_id == entry_id || receipt_id == stack_id
    {
        return Err("wrong_role_bytes_or_identity");
    }
    held.verify()?;
    Ok(Pair { entry, stack, marker: r.marker, receipt_sha256: expected, _held: held })
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
mod windows {
    use crate::Audit;
    use std::fs::{File, OpenOptions};
    use std::io::Read;
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
    use std::path::{Component, Path, PathBuf, Prefix};
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_SHARE_READ, FILE_SHARE_WRITE, GetDriveTypeW, GetFileInformationByHandle,
        GetFinalPathNameByHandleW,
    };

    #[derive(PartialEq, Eq, Clone, Copy)]
    pub(crate) struct Id(u32, u32, u32);

    struct Held {
        file: File,
        path: PathBuf,
        id: Id,
        directory: bool,
    }

    pub(crate) struct Trial {
        path: PathBuf,
        dirs: Vec<Held>,
        files: std::cell::RefCell<Vec<Held>>,
    }

    fn info(file: &File) -> Audit<BY_HANDLE_FILE_INFORMATION> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // The file retains its handle throughout the call; the output struct is initialized.
        let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
        if ok == 0 { Err("file_identity_unavailable") } else { Ok(info) }
    }

    fn id(i: &BY_HANDLE_FILE_INFORMATION) -> Id {
        Id(i.dwVolumeSerialNumber, i.nFileIndexHigh, i.nFileIndexLow)
    }

    fn final_path(file: &File, expected: &Path) -> Audit<()> {
        let mut buf = [0u16; 1024];
        // Only a handle already opened for this component is queried.
        let n = unsafe {
            GetFinalPathNameByHandleW(file.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0)
        } as usize;
        let comparison = r"\\?\".encode_utf16().chain(expected.as_os_str().encode_wide());
        if n == 0 || n >= buf.len() || !buf[..n].iter().copied()
            .map(fold).eq(comparison.map(fold))
        {
            return Err("noncanonical_handle_path");
        }
        Ok(())
    }

    fn fold(c: u16) -> u16 {
        if (u16::from(b'A')..=u16::from(b'Z')).contains(&c) { c + 32 } else { c }
    }

    fn attrs(i: &BY_HANDLE_FILE_INFORMATION, directory: bool) -> Audit<()> {
        const REPARSE: u32 = 0x400;
        const DIRECTORY: u32 = 0x10;
        const DEVICE: u32 = 0x40;
        if i.dwFileAttributes & (REPARSE | DEVICE) != 0 ||
            (i.dwFileAttributes & DIRECTORY != 0) != directory ||
            (!directory && i.nNumberOfLinks != 1) || id(i) == Id(0, 0, 0)
        {
            return Err("nonordinary_or_linked_input");
        }
        Ok(())
    }

    impl Held {
        fn open(path: PathBuf, directory: bool) -> Audit<Self> {
            let mut o = OpenOptions::new();
            if directory {
                o.access_mode(0x80); // FILE_READ_ATTRIBUTES
                o.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE); // deny rename/delete
                o.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
            } else {
                o.read(true).share_mode(FILE_SHARE_READ).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
            }
            let file = o.open(&path).map_err(|_| "local_file_open_failed")?;
            let meta = info(&file)?;
            attrs(&meta, directory)?;
            final_path(&file, &path)?;
            Ok(Self { file, path, id: id(&meta), directory })
        }

        fn verify(&self) -> Audit<BY_HANDLE_FILE_INFORMATION> {
            let i = info(&self.file)?;
            attrs(&i, self.directory)?;
            if id(&i) != self.id { return Err("file_identity_changed"); }
            final_path(&self.file, &self.path)?;
            Ok(i)
        }
    }

    impl Trial {
        pub(crate) fn open(path: PathBuf) -> Audit<Self> {
            let raw: Vec<u16> = path.as_os_str().encode_wide().take(513).collect();
            if raw.len() > 512 || raw.iter().any(|&x| x < 32 || x > 126) {
                return Err("requires_neutral_local_path");
            }
            let mut components = path.components();
            let Some(Component::Prefix(prefix)) = components.next() else {
                return Err("requires_neutral_local_path");
            };
            let Prefix::Disk(drive) = prefix.kind() else { return Err("requires_neutral_local_path"); };
            if components.next() != Some(Component::RootDir) { return Err("requires_neutral_local_path"); }
            let mut root = PathBuf::from(format!("{}:\\", char::from(drive)));
            let mut root_display: Vec<u16> = root.as_os_str().encode_wide().collect();
            root_display.push(0);
            // DRIVE_FIXED only: not a user-provided network or removable drive.
            if unsafe { GetDriveTypeW(root_display.as_ptr()) } != 3 {
                return Err("requires_fixed_local_drive");
            }
            let mut dirs = vec![Held::open(root.clone(), true)?];
            for component in components {
                let Component::Normal(name) = component else { return Err("requires_neutral_local_path"); };
                let name = name.to_str().ok_or("requires_neutral_local_path")?;
                if dirs.len() >= 33 || (name.ends_with('.') || name.ends_with(' ')) ||
                    !name.bytes().all(|c| c.is_ascii_alphanumeric() || b" ._-".contains(&c))
                {
                    return Err("requires_neutral_local_path");
                }
                let first = name.split('.').next().unwrap_or("").to_ascii_uppercase();
                if ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
                    "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7",
                    "LPT8", "LPT9"].contains(&first.as_str())
                {
                    return Err("requires_neutral_local_path");
                }
                root.push(name);
                dirs.push(Held::open(root.clone(), true)?);
            }
            if dirs.len() < 2 || !raw.into_iter().map(fold).eq(root.as_os_str().encode_wide().map(fold)) {
                return Err("requires_neutral_local_path");
            }
            Ok(Self { path: root, dirs, files: Default::default() })
        }

        pub(crate) fn read(&self, name: &'static str, max: usize) -> Audit<(Vec<u8>, Id)> {
            if !["entry.obj", "stack.obj", "unapproved-result.json"].contains(&name) {
                return Err("unknown_trial_role");
            }
            self.verify()?;
            let handle = Held::open(self.path.join(name), false)?;
            let before = handle.verify()?;
            let len = (u64::from(before.nFileSizeHigh) << 32) | u64::from(before.nFileSizeLow);
            if len == 0 || len > max as u64 { return Err("trial_file_size_limit"); }
            let mut bytes = Vec::with_capacity(len as usize);
            (&handle.file).take(len + 1).read_to_end(&mut bytes).map_err(|_| "trial_read_failed")?;
            let after = handle.verify()?;
            if bytes.len() as u64 != len || before.nFileSizeLow != after.nFileSizeLow ||
                before.nFileSizeHigh != after.nFileSizeHigh ||
                before.ftLastWriteTime.dwHighDateTime != after.ftLastWriteTime.dwHighDateTime ||
                before.ftLastWriteTime.dwLowDateTime != after.ftLastWriteTime.dwLowDateTime
            {
                return Err("trial_file_changed");
            }
            let id = handle.id;
            self.files.borrow_mut().push(handle);
            Ok((bytes, id))
        }

        pub(crate) fn verify(&self) -> Audit<()> {
            for dir in &self.dirs { dir.verify()?; }
            for file in self.files.borrow().iter() { file.verify()?; }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_fixture_is_bound_to_exact_digest_and_unapproved() {
        let marker = format!("wang_fs_root_input_v1_{}", "f".repeat(64));
        let mut r = serde_json::json!({
            "format": "wang-checked-entry-local-result/1", "marker": marker,
            "entry": { "sha256": "b".repeat(64), "machine": "AMD64-COFF", "bytes": 20 },
            "stack": { "sha256": "c".repeat(64), "machine": "AMD64-COFF", "bytes": 20 },
            "provisioned": false, "approved": false, "releaseEligible": false
        });
        let good = serde_json::to_vec(&r).unwrap();
        assert!(read_receipt(&good, &sha(&good)).is_ok());
        r["approved"] = serde_json::Value::Bool(true);
        let bad = serde_json::to_vec(&r).unwrap();
        assert!(matches!(read_receipt(&bad, &sha(&bad)), Err("not_unapproved_trial_receipt")));
        assert!(matches!(read_receipt(&bad, &sha(&good)), Err("wrong_receipt_digest")));
    }
}
