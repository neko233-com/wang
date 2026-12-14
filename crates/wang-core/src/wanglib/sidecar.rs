//! The archive rename is the public commit point. Prepare the required
//! report first, retaining its original handle until the rename either
//! succeeds or rolls back. This is not a crash-atomic two-file snapshot.
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::Path;

fn check_report_size(bytes: u64, kind: &str) -> io::Result<()> {
    if bytes > 16 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{kind} pack report exceeds 16 MiB ({bytes} bytes)"),
        ));
    }
    Ok(())
}

pub(super) fn commit(
    path: &Path,
    report: &[u8],
    publish: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    // A report published today must be eligible for rollback on the next build.
    check_report_size(report.len() as u64, "new")
        .map_err(|err| format!("cannot prepare {}: {err}", path.display()))?;
    let (mut file, previous) =
        reserve(path).map_err(|err| format!("cannot prepare {}: {err}", path.display()))?;
    if previous.as_deref() == Some(report) {
        // Keep the reservation through publication even if the report did
        // not change (a source-only update is common).
        return publish();
    }
    let result = overwrite(&mut file, report)
        .map_err(|err| format!("cannot write {}: {err}", path.display()))
        .and_then(|()| publish());
    let Err(primary) = result else { return Ok(()) };

    let rollback = match previous {
        Some(bytes) => overwrite(&mut file, &bytes),
        None => platform::discard(path, &file),
    };
    // A new Windows file marked for disposition disappears on this close.
    drop(file);
    match rollback {
        Ok(()) => Err(primary),
        Err(err) => Err(format!(
            "{primary}; additionally cannot restore {}: {err}",
            path.display()
        )),
    }
}

fn overwrite(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.rewind()?;
    file.write_all(bytes)?;
    // Do not discard the tail of a longer old document before the write.
    file.set_len(bytes.len() as u64)?;
    file.sync_all()
}

fn reserve(path: &Path) -> io::Result<(File, Option<Vec<u8>>)> {
    let new = match fs::symlink_metadata(path) {
        Ok(m) if !m.is_file() || m.file_type().is_symlink() => {
            return Err(io::Error::other("pack report is not a plain file"))
        }
        Ok(_) => false,
        Err(err) if err.kind() == io::ErrorKind::NotFound => true,
        Err(err) => return Err(err),
    };
    let mut options = File::options();
    // No CREATE_ALWAYS or truncation: a raced creation must not be treated
    // as our new file and a raced removal must not silently recreate it.
    options.read(true).write(true).create_new(new);
    platform::configure(&mut options, new);
    let mut file = options.open(path)?;
    #[cfg(unix)]
    file.try_lock().map_err(io::Error::other)?;
    if new {
        return Ok((file, None));
    }
    platform::check_existing(&file)?;
    // Obtain the bound from the reserved file, not the earlier path lookup.
    let len = file.metadata()?.len();
    check_report_size(len, "existing")?;
    let size = usize::try_from(len).map_err(io::Error::other)?;
    let mut before = Vec::new();
    before.try_reserve_exact(size).map_err(io::Error::other)?;
    before.resize(size, 0);
    file.read_exact(&mut before)?;
    Ok((file, Some(before)))
}

#[cfg(windows)]
mod platform {
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use windows_sys::Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE},
        Storage::FileSystem::{
            FileDispositionInfo, FileStandardInfo, GetFileInformationByHandleEx,
            SetFileInformationByHandle, DELETE, FILE_ATTRIBUTE_REPARSE_POINT,
            FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_STANDARD_INFO,
        },
    };

    pub(super) fn configure(options: &mut OpenOptions, new: bool) {
        // No competing open, rename or deletion may take ownership in the
        // middle of publication. Only our own fresh file needs DELETE.
        options
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        if new {
            options.access_mode(GENERIC_READ | GENERIC_WRITE | DELETE);
        }
    }

    pub(super) fn check_existing(file: &File) -> io::Result<()> {
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("pack report is not a plain file"));
        }
        let mut info = FILE_STANDARD_INFO::default();
        // SAFETY: the file stays open and the output buffer is the Win32
        // structure corresponding to FileStandardInfo, with its exact size.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileStandardInfo,
                (&mut info as *mut FILE_STANDARD_INFO).cast(),
                std::mem::size_of_val(&info) as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        if info.NumberOfLinks != 1 {
            return Err(io::Error::other("pack report has more than one link"));
        }
        Ok(())
    }

    pub(super) fn discard(_path: &Path, file: &File) -> io::Result<()> {
        let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        // SAFETY: this handle was opened by CREATE_NEW with DELETE access;
        // the typed disposition structure lives through this synchronous call.
        // Never close it and remove a potentially different path by name.
        let ok = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                (&info as *const FILE_DISPOSITION_INFO).cast(),
                std::mem::size_of_val(&info) as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    use std::fs::{File, OpenOptions};
    use std::io;
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    pub(super) fn configure(_options: &mut OpenOptions, _new: bool) {}

    pub(super) fn check_existing(file: &File) -> io::Result<()> {
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::other("pack report is not a plain file"));
        }
        #[cfg(unix)]
        if metadata.nlink() != 1 {
            return Err(io::Error::other("pack report has more than one link"));
        }
        Ok(())
    }

    #[cfg(unix)]
    pub(super) fn discard(path: &Path, file: &File) -> io::Result<()> {
        let now = std::fs::symlink_metadata(path)?;
        let ours = file.metadata()?;
        if (now.dev(), now.ino()) != (ours.dev(), ours.ino()) {
            return Err(io::Error::other("pack report changed during publication"));
        }
        std::fs::remove_file(path)
    }

    #[cfg(not(unix))]
    pub(super) fn discard(_path: &Path, _file: &File) -> io::Result<()> {
        Err(io::Error::other(
            "cannot verify pack report identity on this target",
        ))
    }
}
