//! One Windows x64 owned ABI2 archive watcher, with no private VM hooks.
//! The external owner stages the archive and controls only the two named gates.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
fn main() -> std::process::ExitCode {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::windows::fs::MetadataExt;
    use std::path::Prefix;
    use std::process::ExitCode;

    fn checked_archive() -> std::io::Result<std::path::PathBuf> {
        let reject = || std::io::Error::new(std::io::ErrorKind::InvalidInput,
            "expected a fresh owned r12b-live-* directory containing only live.wanglib");
        if std::env::args_os().nth(1).is_some() {
            return Err(reject());
        }
        let root = std::env::current_dir()?;
        let local = root.components().next().is_some_and(|component| matches!(
            component,
            std::path::Component::Prefix(prefix) if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        ));
        let named = root.file_name().and_then(OsStr::to_str).is_some_and(|leaf| {
            leaf.strip_prefix("r12b-live-").is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
        });
        if !local || !named {
            return Err(reject());
        }
        const REPARSE_POINT: u32 = 0x400;
        for dir in root.ancestors() {
            let info = fs::symlink_metadata(dir)?;
            if !info.is_dir() || info.file_attributes() & REPARSE_POINT != 0 {
                return Err(reject());
            }
        }
        let mut entries = fs::read_dir(&root)?;
        let entry = entries.next().transpose()?.ok_or_else(reject)?;
        if entry.file_name().as_os_str() != OsStr::new("live.wanglib") || entries.next().transpose()?.is_some() {
            return Err(reject());
        }
        let archive = entry.path();
        let info = fs::symlink_metadata(&archive)?;
        if !info.is_file() || info.file_attributes() & REPARSE_POINT != 0 {
            return Err(reject());
        }
        Ok(archive)
    }

    let path = match checked_archive() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("R12B_OWNER_INPUT_REFUSED: {error}");
            return ExitCode::from(2);
        }
    };
    let completed = wang_host::run_owned_archive(&path, true);
    println!("R12B_OWNER_WATCHER_JOINED={}", completed.watcher_joined);
    let workers_joined = match completed.workers {
        Some(receipt) => {
            println!("R12B_OWNER_WORKERS_JOINED={} PANICKED={}", receipt.joined, receipt.panicked);
            receipt.joined > 0 && receipt.panicked == 0
        }
        None => {
            println!("R12B_OWNER_WORKERS_UNATTESTED");
            false
        }
    };
    println!("R12B_OWNER_VM_EXIT={}", completed.exit_code);
    if completed.exit_code == 36 && completed.watcher_joined && workers_joined {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
fn main() -> std::process::ExitCode {
    eprintln!("This focused owned-archive witness requires Windows x64 MSVC");
    std::process::ExitCode::from(2)
}
