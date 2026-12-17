//! Create only the one fixed, absent protected account-policy directory.
//! No adoption, ACL repair, fallback API or content-store provisioning.
use super::{
    check_acl, identity, operator_sid, physical, writer::born_security, Held, HeldAccountParent,
    Role, DIRECTORY,
};
use super::super::{ConfirmedPolicySetup, ModuleSetupError as Failure};
use std::{
    fs::File,
    os::windows::{ffi::OsStrExt, io::FromRawHandle},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, HANDLE, INVALID_HANDLE_VALUE},
    Security::SECURITY_ATTRIBUTES,
    Storage::FileSystem::{FILE_GENERIC_READ, FILE_SHARE_READ},
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
};

// Exact 10.0.26100.0 fileapi.h Win64 signature. Only a fixed already
// loaded Kernel32 export is used, so older hosts can still run Wang.
type CreateDirectory2 = unsafe extern "system" fn(
    *const u16, u32, u32, u32, *mut SECURITY_ATTRIBUTES,
) -> HANDLE;
const KERNEL32: &[u16] = &[107, 101, 114, 110, 101, 108, 51, 50, 46, 100, 108, 108, 0];

fn creator() -> Result<CreateDirectory2, Failure> {
    // SAFETY: NUL-terminated fixed system module/export names. The precise
    // Windows SDK ABI is checked in source; we never load another library.
    unsafe {
        let module = GetModuleHandleW(KERNEL32.as_ptr());
        if module.is_null() { return Err(Failure::UnsupportedHost); }
        let proc = GetProcAddress(module, b"CreateDirectory2W\0".as_ptr())
            .ok_or(Failure::UnsupportedHost)?;
        Ok(std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateDirectory2>(proc))
    }
}

pub(super) fn create(approved: ConfirmedPolicySetup) -> Result<(), Failure> {
    let owner = operator_sid().map_err(|_| Failure::AccountPolicyRefused)?;
    if owner != approved.operator_sid { return Err(Failure::AccountPolicyRefused); }
    let create = creator()?; // no KnownFolder/ACL access if the export is unsupported
    let parent = HeldAccountParent::open(Some(approved.operator_sid.as_slice()))
        .map_err(|_| Failure::AccountPolicyRefused)?;
    let directory = parent.directory().map_err(|_| Failure::AccountPolicyRefused)?;
    let path = directory.path.join(DIRECTORY);
    let expected = directory.real.join(DIRECTORY);
    let mut name: Vec<_> = path.as_os_str().encode_wide().take(513).collect();
    if name.is_empty() || name.len() > 512 || name.contains(&0) {
        return Err(Failure::AccountPolicyRefused);
    }
    name.push(0);
    let descriptor = born_security(&parent.owner, true).map_err(|_| Failure::AccountPolicyRefused)?;
    let mut security = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    parent.recheck().map_err(|_| Failure::AccountPolicyRefused)?;
    // SAFETY: held verified parent, one direct canonical fixed leaf, a
    // bounded NUL-terminated name, and live noninheritable born ACL.
    // DIRECTORY_FLAGS_DISALLOW_PATH_REDIRECTS = 1. No fallback/create-open.
    let raw = unsafe { create(name.as_ptr(), FILE_GENERIC_READ, FILE_SHARE_READ, 1, &mut security) };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return match unsafe { GetLastError() } {
            ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS => Err(Failure::ExistingUnchanged),
            _ => Err(Failure::AccountPolicyRefused),
        };
    }
    // SAFETY: successful native call returned the one original handle.
    // Any uncertainty below leaves the object unadopted and never deletes it.
    let handle = unsafe { File::from_raw_handle(raw) };
    let owned = Held::from_file(path, Role::PolicyDirectory, &parent.owner, handle)
        .map_err(|_| Failure::Unconfirmed)?;
    if owned.id.volume != directory.id.volume || owned.real != expected {
        return Err(Failure::Unconfirmed);
    }
    parent.recheck().map_err(|_| Failure::Unconfirmed)?;
    if identity(&owned.file, true).map_err(|_| Failure::Unconfirmed)? != owned.id
        || physical(&owned.file).map_err(|_| Failure::Unconfirmed)? != expected
    { return Err(Failure::Unconfirmed); }
    check_acl(&owned.file, &parent.owner, Role::PolicyDirectory).map_err(|_| Failure::Unconfirmed)?;
    Ok(())
}
