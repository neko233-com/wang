//! User-scoped Windows authentication. The same OS user is already trusted
//! to run the compiler and can clear or replace their own cache.
use std::ffi::{c_void, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::ptr::{null, null_mut};
use std::slice;

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    FILE_SHARE_WRITE,
};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows_sys::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_LocalAppData};

use super::*;

pub(super) fn open_current() -> Option<impl Store> {
    open_namespace("Wang.NativeObjectCache.v2")
}

pub(super) fn open_current_partition() -> Option<impl Store> {
    open_namespace("Wang.NativeModulePartitionCache.v1")
}

fn open_namespace(name: &str) -> Option<impl Store> {
    let image = current_image()?;
    let base = local_app_data()?;
    let root = base.ancestors().last()?;
    let volume: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
    // DRIVE_FIXED. Cache data is not shared or stored on a remote volume.
    if unsafe { GetDriveTypeW(volume.as_ptr()) } != 3 { return None; }
    let mut guards = Vec::new();
    for ancestor in base.ancestors().collect::<Vec<_>>().into_iter().rev() {
        guards.push(open_directory(ancestor)?);
    }
    let directory = base.join(name);
    match fs::create_dir(&directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(_) => return None,
    }
    guards.push(open_directory(&directory)?);
    Some(FilesystemStore { directory, image, protector: Dpapi { _directories: guards } })
}

fn open_directory(path: &Path) -> Option<File> {
    let directory = OpenOptions::new().read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(path).ok()?;
    let metadata = directory.metadata().ok()?;
    if !metadata.is_dir() || is_reparse(&metadata) { return None; }
    // Hold a handle without FILE_SHARE_DELETE while using the cache path.
    Some(directory)
}

fn current_image() -> Option<Key> {
    let path = std::env::current_exe().ok()?;
    let mut file = OpenOptions::new().read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .share_mode(FILE_SHARE_READ)
        .open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || is_reparse(&metadata) || metadata.len() > 512 * 1024 * 1024 {
        return None;
    }
    let mut hash = Sha256::new();
    let mut read = 0u64;
    let mut block = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut block).ok()?;
        if count == 0 { break; }
        read += count as u64;
        hash.update(&block[..count]);
    }
    (read != 0 && read == metadata.len()).then(|| hash.finalize().into())
}

fn local_app_data() -> Option<PathBuf> {
    // SAFETY: COM is paired on this thread. The Shell returns a UTF-16 string
    // allocated with CoTaskMemAlloc (freed even if the returned path is unusable).
    unsafe {
        let state = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        if state < 0 { return None; }
        let mut raw = null_mut();
        let status = SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, null_mut(), &mut raw);
        let result = if status >= 0 && !raw.is_null() {
            let length = (0..32768).find(|index| *raw.add(*index) == 0);
            length.map(|length| PathBuf::from(OsString::from_wide(slice::from_raw_parts(raw, length))))
                .filter(|path| path.is_absolute())
        } else {
            None
        };
        CoTaskMemFree(raw.cast());
        CoUninitialize();
        result
    }
}

struct Dpapi {
    _directories: Vec<File>,
}

impl Protector for Dpapi {
    fn protect(&self, plaintext: &[u8]) -> Option<Vec<u8>> {
        dpapi(plaintext, true)
    }

    fn unprotect(&self, ciphertext: &[u8]) -> Option<Vec<u8>> {
        dpapi(ciphertext, false)
    }
}

fn dpapi(input: &[u8], protect: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(input.len()).ok()?, pbData: input.as_ptr().cast_mut() };
    let entropy = CRYPT_INTEGER_BLOB { cbData: TAG.len() as u32, pbData: TAG.as_ptr().cast_mut() };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    // SAFETY: inputs have the lengths of their backing slices and are
    // borrowed only during the call. DPAPI allocates the independent result.
    // No CRYPTPROTECT_LOCAL_MACHINE: bind authentication to the OS user.
    let success = unsafe {
        if protect {
            CryptProtectData(&input, null(), &entropy, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, null_mut(), &entropy, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        }
    };
    let length = output.cbData as usize;
    let result = if success != 0 && !output.pbData.is_null() && length <= MAX_PROTECTED {
        // SAFETY: the successful result is an allocation of cbData bytes.
        Some(unsafe { slice::from_raw_parts(output.pbData, length) }.to_vec())
    } else {
        None
    };
    if !output.pbData.is_null() {
        // SAFETY: DPAPI gives ownership of its LocalAlloc buffer to the caller.
        unsafe { LocalFree(output.pbData.cast::<c_void>()); }
    }
    result
}

#[cfg(test)]
#[test]
fn image_identity_matches_the_bytes_of_this_executable() {
    let image = fs::read(std::env::current_exe().unwrap()).unwrap();
    let expected: Key = Sha256::digest(&image).into();
    assert_eq!(current_image(), Some(expected));
}
