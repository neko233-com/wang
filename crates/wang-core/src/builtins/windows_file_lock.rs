use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, Prefix};

use windows_sys::Win32::{
    Foundation::{ERROR_SHARING_VIOLATION, GENERIC_WRITE},
    Storage::FileSystem::{
        FileAttributeTagInfo, GetFileInformationByHandleEx, GetFileType,
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_TYPE_DISK,
    },
};

use super::{map_io_err, SysErr};

// Shared by the Windows operations limited to plain local files. The caller
// has already normalized and checked the sandbox path.
pub(super) fn is_plain_local(path: &Path) -> bool {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    if !matches!(prefix.kind(), Prefix::Disk(_)) || parts.next() != Some(Component::RootDir) {
        return false;
    }
    let mut leaf = false;
    for part in parts {
        let Component::Normal(name) = part else {
            return false;
        };
        let Some(name) = name.to_str() else {
            return false;
        };
        if !plain_component(name) {
            return false;
        }
        leaf = true;
    }
    leaf
}

fn plain_component(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with(' ')
        || name.ends_with('.')
        || name.bytes().any(|b| b < 32 || b":*?\"<>|".contains(&b))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("").trim_end_matches(' ');
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .iter()
        .any(|device| stem.eq_ignore_ascii_case(device))
    {
        return false;
    }
    if let (Some(head), Some(tail)) = (stem.get(..3), stem.get(3..)) {
        if (head.eq_ignore_ascii_case("COM") || head.eq_ignore_ascii_case("LPT"))
            && matches!(tail, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
                | "\u{00b9}" | "\u{00b2}" | "\u{00b3}")
        {
            return false;
        }
    }
    true
}

pub(super) fn acquire(path: &Path, input: &str) -> Result<File, SysErr> {
    let named_error = |kind: &'static str, message: &str| SysErr {
        kind,
        message: message.into(),
        path: input.into(),
    };
    if !is_plain_local(path) {
        return Err(named_error("InvalidPath", "filesystem lock needs a plain local file"));
    }
    // OPEN_ALWAYS, with no truncation and no write or delete sharing. Sharing
    // permits a normal reader that itself shares writes; no data read is needed.
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .access_mode(GENERIC_WRITE | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|err| {
            if err.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) {
                named_error("AlreadyExists", "filesystem lock is already held")
            } else {
                map_io_err(&err, input)
            }
        })?;
    let handle = file.as_raw_handle();
    // SAFETY: file owns and keeps handle live; the call only inspects its type.
    if unsafe { GetFileType(handle) } != FILE_TYPE_DISK {
        return Err(named_error("InvalidPath", "filesystem lock needs a plain local file"));
    }
    let mut attrs = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: the live handle and exact-size initialized output structure stay
    // valid for the call. Inspect returned attributes only on success.
    if unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileAttributeTagInfo,
            (&mut attrs as *mut FILE_ATTRIBUTE_TAG_INFO).cast(),
            std::mem::size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    } == 0
    {
        return Err(map_io_err(&io::Error::last_os_error(), input));
    }
    if attrs.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(named_error("SandboxViolation", "cannot follow a sandbox redirect"));
    }
    if attrs.FileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
        return Err(named_error("InvalidPath", "filesystem lock needs a plain local file"));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::is_plain_local;
    use std::path::Path;

    #[test]
    fn windows_file_lock_path_admits_only_plain_normalized_components() {
        for name in [
            r"C:\owned\settings.lock", r"c:\owned\Company Notes.lock", r"C:\owned\lpt10.lock",
            r"C:\owned\.lock",
        ] {
            assert!(is_plain_local(Path::new(name)), "{name}");
        }
        for name in [
            r"C:\", r"locks\settings.lock", r"\\host\share\settings.lock",
            r"\\?\C:\owned\settings.lock", r"C:\owned\settings.lock:alt",
            r"C:\owned\NUL .lock", r"C:\owned\ConOut$.lock", r"C:\owned\settings.lock.",
            r"C:\owned \settings.lock", "C:\\owned\\COM\u{00b9}.lock",
        ] {
            assert!(!is_plain_local(Path::new(name)), "{name}");
        }
    }
}
