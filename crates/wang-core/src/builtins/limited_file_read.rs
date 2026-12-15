use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::{map_io_err, SysErr};

const MAX_BYTES: i64 = 1_048_576;
const HEX: &[u8; 16] = b"0123456789abcdef";

pub(super) struct Limit(usize);

impl Limit {
    pub(super) fn checked(value: i64, path: &str) -> Result<Self, SysErr> {
        if !(0..=MAX_BYTES).contains(&value) {
            return Err(failure("InvalidLimit", "file byte limit must be 0..1048576", path));
        }
        Ok(Self(value as usize))
    }
}

fn failure(kind: &'static str, message: &str, path: &str) -> SysErr {
    SysErr { kind, message: message.into(), path: path.into() }
}

// Do not block the VM on a FIFO or follow a redirect on platforms without
// a held-file admission policy. This first implementation is Windows-only.
#[cfg(not(windows))]
pub(super) fn open(_path: &Path, input: &str) -> Result<File, SysErr> {
    Err(failure("Unsupported", "bounded file reads require Windows", input))
}

#[cfg(windows)]
pub(super) fn open(path: &Path, input: &str) -> Result<File, SysErr> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        if !super::windows_file_lock::is_plain_local(path) {
            return Err(failure("InvalidPath", "bounded read needs a plain local file", input));
        }
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path).map_err(|e| map_io_err(&e, input))?;
    let meta = file.metadata().map_err(|e| map_io_err(&e, input))?;
    {
        use std::os::windows::fs::MetadataExt;
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileType, FILE_TYPE_DISK, FILE_ATTRIBUTE_REPARSE_POINT,
        };
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(failure("SandboxViolation", "cannot follow a sandbox redirect", input));
        }
        // SAFETY: this inspects the handle owned by file, which is live.
        if unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK {
            return Err(failure("InvalidPath", "bounded read needs a plain local file", input));
        }
    }
    if !meta.is_file() {
        return Err(failure("InvalidPath", "bounded read needs a plain local file", input));
    }
    Ok(file)
}

// No pathname reopen, bulk read, text conversion, or partial success. Hex is
// the existing JSON-envelope carrier, not a second unbounded input buffer.
pub(super) fn read_hex(input: &mut impl Read, limit: Limit, path: &str) -> Result<String, SysErr> {
    let max = limit.0;
    let mut output = String::new();
    output.try_reserve_exact(max * 2).map_err(|_| {
        failure("IoError", "bounded file buffer allocation failed", path)
    })?;
    let mut scratch = [0u8; 4096];
    let mut total = 0;
    while total < max {
        let want = (max - total).min(scratch.len());
        let got = input.read(&mut scratch[..want]).map_err(|e| map_io_err(&e, path))?;
        if got > want {
            return Err(failure("IoError", "file returned an invalid read length", path));
        }
        if got == 0 {
            return Ok(output);
        }
        for byte in &scratch[..got] {
            output.push(HEX[usize::from(*byte >> 4)] as char);
            output.push(HEX[usize::from(*byte & 15)] as char);
        }
        total += got;
    }
    // A file of exactly max bytes must succeed. Retain no byte from the probe.
    if input.read(&mut scratch[..1]).map_err(|e| map_io_err(&e, path))? != 0 {
        return Err(failure("LimitExceeded", "file exceeds the byte limit", path));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor, Read};

    use super::{read_hex, Limit};

    #[test]
    fn limited_file_read_uses_one_handle_and_at_most_one_extra_byte() {
        let file = [0, 0xff, 0xa6, 0x5a, 0x2b];
        let mut exact = Cursor::new(file);
        assert!(matches!(read_hex(&mut exact, Limit(5), "level"), Ok(s) if s == "00ffa65a2b"));
        assert_eq!(exact.position(), 5);

        let mut excessive = Cursor::new(file);
        assert!(matches!(read_hex(&mut excessive, Limit(3), "level"),
            Err(err) if err.kind == "LimitExceeded" && err.path == "level"));
        assert_eq!(excessive.position(), 4);

        let mut empty = Cursor::new([] as [u8; 0]);
        assert!(matches!(read_hex(&mut empty, Limit(0), "level"), Ok(s) if s.is_empty()));
        let mut zero = Cursor::new(file);
        assert!(matches!(read_hex(&mut zero, Limit(0), "level"),
            Err(err) if err.kind == "LimitExceeded"));
        assert_eq!(zero.position(), 1);
        for bad in [-1, 1_048_577, i64::MAX] {
            assert!(matches!(Limit::checked(bad, "level"), Err(err) if err.kind == "InvalidLimit"));
        }

        struct Fault(bool);
        impl Read for Fault {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                if self.0 {
                    return Err(io::Error::other("synthetic bounded stream failure"));
                }
                self.0 = true;
                out[0] = 0xff;
                Ok(1)
            }
        }
        for budget in [1, 5] {
            // Fail during the EOF probe or a short read's continuation.
            assert!(matches!(read_hex(&mut Fault(false), Limit(budget), "level"),
                Err(err) if err.kind == "IoError"));
        }
        let mut across = Cursor::new(vec![0xaa; 4097]);
        assert!(matches!(read_hex(&mut across, Limit(4097), "level"),
            Ok(s) if s == "aa".repeat(4097)));
    }
}
