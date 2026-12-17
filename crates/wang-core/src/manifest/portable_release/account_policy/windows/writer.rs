//! Existing-root, create-once account approval writer. No approval can be
//! manufactured by the store, release claims, a project, or this module.
use super::{
    check_acl, identity, operator_sid, physical, read_row, slot_name, FileId, HeldPolicyRoot, Role, SecurityBlock,
};
use super::super::{
    canonical_approval_row, AccountApprovalWrite, AccountApprovalWriteRefusal as Failure,
    ConfirmedOperatorApproval, PolicyRows,
};
use std::{
    ffi::{OsStr, OsString},
    fs::File,
    io::Write,
    mem::{align_of, offset_of, size_of},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle}},
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::atomic::{AtomicU64, Ordering},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_FILE_NOT_FOUND, INVALID_HANDLE_VALUE},
    Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
    Security::SECURITY_ATTRIBUTES,
    Storage::FileSystem::{
        CreateFileW, SetFileInformationByHandle, FileDispositionInfo, FileRenameInfo,
        FILE_DISPOSITION_INFO, FILE_RENAME_INFO, CREATE_NEW, DELETE, FILE_ATTRIBUTE_NORMAL,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
    },
};

type Result<T> = std::result::Result<T, Failure>;
static NEXT: AtomicU64 = AtomicU64::new(0);

pub(super) fn born_security(owner: &[u8], directory: bool) -> Result<SecurityBlock> {
    // TokenUser was read and bounded by the account reader. Only the
    // decimal spelling of its NT-authority SID may enter the fixed SDDL.
    if owner.len() < 12 || owner[0] != 1 || owner[1] > 15
        || owner[2..8] != [0, 0, 0, 0, 0, 5] || owner.len() != 8 + usize::from(owner[1]) * 4
    { return Err(Failure::Refused); }
    let mut current = String::from("S-1-5");
    for part in owner[8..].chunks_exact(4) {
        current.push('-');
        current.push_str(&u32::from_le_bytes(part.try_into().map_err(|_| Failure::Refused)?).to_string());
    }
    let inherit = if directory { "OICI" } else { "" };
    let sddl = format!("O:{current}D:P(A;{inherit};FA;;;{current})(A;{inherit};FA;;;BA)(A;{inherit};FA;;;SY)");
    let units: Vec<u16> = sddl.encode_utf16().chain(Some(0)).collect();
    let mut descriptor = SecurityBlock(null_mut());
    // SAFETY: a bounded NUL-terminated string and the one LocalAlloc
    // descriptor are both owned until CreateFileW returns.
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(units.as_ptr(),
        SDDL_REVISION_1, &mut descriptor.0, null_mut()) } == 0 || descriptor.0.is_null()
    { return Err(Failure::Refused); }
    Ok(descriptor)
}

fn native_name(path: &Path) -> Result<Vec<u16>> {
    let name: Vec<_> = path.as_os_str().encode_wide().take(513).collect();
    if !path.is_absolute() || name.is_empty() || name.len() > 512 || name.contains(&0) {
        return Err(Failure::Refused);
    }
    Ok(name)
}

/// Zeroed FILE_RENAME_INFO (ReplaceIfExists=FALSE, RootDirectory=NULL)
/// and its trailing UTF-16 byte extent. The target is the exact direct
/// sibling already selected under the separately held account directory.
fn rename_on_handle(file: &File, destination: &Path) -> Result<bool> {
    let name = native_name(destination)?;
    let from = offset_of!(FILE_RENAME_INFO, FileName);
    let length_at = offset_of!(FILE_RENAME_INFO, FileNameLength);
    let bytes = name.len() * size_of::<u16>();
    // Keep native struct alignment and zeroed native padding. Never pass a
    // Rust byte-vector cast as an aligned FILE_RENAME_INFO object.
    if align_of::<FILE_RENAME_INFO>() > align_of::<u64>()
        || length_at + size_of::<u32>() > from || from > size_of::<FILE_RENAME_INFO>()
    { return Err(Failure::Refused); }
    let extent = size_of::<FILE_RENAME_INFO>() + bytes;
    let mut aligned = vec![0u64; extent.div_ceil(size_of::<u64>())];
    // SAFETY: aligned, initialized, writable backing for the exact extent.
    let buffer = unsafe { std::slice::from_raw_parts_mut(aligned.as_mut_ptr().cast::<u8>(), extent) };
    buffer[length_at..length_at + 4].copy_from_slice(&(bytes as u32).to_ne_bytes());
    for (target, unit) in buffer[from..from + bytes].chunks_exact_mut(2).zip(name) {
        target.copy_from_slice(&unit.to_ne_bytes());
    }
    // SAFETY: live writable-by-policy stage handle with DELETE access,
    // valid non-replacing ABI and a canonical absolute destination.
    Ok(unsafe { SetFileInformationByHandle(file.as_raw_handle(), FileRenameInfo,
        aligned.as_ptr().cast(), extent as u32) } != 0)
}

struct Stage<'root> {
    parent: &'root HeldPolicyRoot,
    file: File,
    path: PathBuf,
    real: PathBuf,
    id: FileId,
    retire_on_drop: bool,
}

impl<'root> Stage<'root> {
    fn create(parent: &'root HeldPolicyRoot) -> Result<Self> {
        parent.recheck().map_err(|_| Failure::Refused)?;
        let root = parent.directory().map_err(|_| Failure::Refused)?;
        let descriptor = born_security(&parent.owner, false)?;
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        for _ in 0..8 {
            let serial = NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |last| last.checked_add(1))
                .map_err(|_| Failure::Refused)?;
            let leaf = OsString::from(format!(".approval-stage-{}-{}", std::process::id(), serial));
            let path = root.path.join(&leaf);
            let mut name = native_name(&path)?;
            name.push(0);
            // SAFETY: live protected descriptor, bounded NUL-terminated
            // exact sibling path and exclusive create-new only.
            let raw = unsafe { CreateFileW(name.as_ptr(), FILE_GENERIC_READ | FILE_GENERIC_WRITE | DELETE,
                0, &security, CREATE_NEW, FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT, null_mut()) };
            if raw == INVALID_HANDLE_VALUE || raw.is_null() {
                if matches!(unsafe { GetLastError() }, ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS) {
                    continue; // never acquire, inspect or remove the incumbent stage
                }
                return Err(Failure::Refused);
            }
            // SAFETY: success returned one owned ordinary file candidate.
            let file = unsafe { File::from_raw_handle(raw) };
            let id = identity(&file, false).map_err(|_| Failure::Unconfirmed)?;
            let stage = Self { parent, file, path, real: root.real.join(leaf), id, retire_on_drop: true };
            stage.require_at(&stage.real)?;
            if stage.file.metadata().map_err(|_| Failure::Unconfirmed)?.len() != 0 {
                return Err(Failure::Unconfirmed);
            }
            return Ok(stage);
        }
        Err(Failure::Refused)
    }

    fn require_at(&self, exact: &Path) -> Result<()> {
        let root = self.parent.directory().map_err(|_| Failure::Unconfirmed)?;
        self.parent.recheck().map_err(|_| Failure::Unconfirmed)?;
        if self.id.volume != root.id.volume || exact.parent() != Some(root.real.as_path())
            || identity(&self.file, false).map_err(|_| Failure::Unconfirmed)? != self.id
            || physical(&self.file).map_err(|_| Failure::Unconfirmed)? != exact
        { return Err(Failure::Unconfirmed); }
        check_acl(&self.file, &self.parent.owner, Role::PolicySlot).map_err(|_| Failure::Unconfirmed)
    }

    fn retire_original_stage(&mut self) -> Result<()> {
        self.retire_on_drop = false; // one attempt, never remove an unknown name
        self.require_at(&self.real)?;
        let flags = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        // SAFETY: exact original stage (not final) on this exclusive DELETE
        // handle, after rechecking identity, ACL and physical parent.
        if unsafe { SetFileInformationByHandle(self.file.as_raw_handle(), FileDispositionInfo,
            (&flags as *const FILE_DISPOSITION_INFO).cast(), size_of::<FILE_DISPOSITION_INFO>() as u32) } == 0
        { return Err(Failure::Unconfirmed); }
        Ok(())
    }

    fn retire(mut self) -> Result<()> {
        self.retire_original_stage()?;
        let path = self.path.clone();
        let parent = self.parent;
        drop(self);
        parent.recheck().map_err(|_| Failure::Unconfirmed)?;
        let probe = File::options().read(true)
            .share_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&path);
        if !probe.is_err_and(|error| error.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32)) {
            return Err(Failure::Unconfirmed);
        }
        parent.recheck().map_err(|_| Failure::Unconfirmed)
    }

    fn write_exact(&mut self, row: &[u8]) -> Result<()> {
        self.file.write_all(row).and_then(|()| self.file.sync_all()).map_err(|_| Failure::Refused)?;
        self.require_at(&self.real)?;
        if read_row(&self.file).map_err(|_| Failure::Unconfirmed)?.as_slice() != row {
            return Err(Failure::Unconfirmed);
        }
        Ok(())
    }
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        if self.retire_on_drop { let _ = self.retire_original_stage(); }
    }
}

fn incumbent(root: &HeldPolicyRoot, approval: &ConfirmedOperatorApproval, wanted: &[u8]) -> Result<Option<AccountApprovalWrite>> {
    let Some(existing) = root.try_slot(&approval.route).map_err(|_| Failure::Refused)? else { return Ok(None); };
    let file = read_row(&existing.file).map_err(|_| Failure::Refused)?;
    existing.recheck(&root.owner).map_err(|_| Failure::Refused)?;
    root.recheck().map_err(|_| Failure::Refused)?;
    let rows = PolicyRows::parse(&file).map_err(|_| Failure::Refused)?;
    if rows.0.len() != 1 { return Err(Failure::Refused); }
    rows.get(&approval.route).map_err(|_| Failure::Refused)?;
    if file.as_slice() != wanted { return Err(Failure::ConflictingApproval); }
    Ok(Some(AccountApprovalWrite::AlreadyExact))
}

pub(super) fn write_confirmed(approval: ConfirmedOperatorApproval) -> Result<AccountApprovalWrite> {
    let row = canonical_approval_row(&approval)?;
    if operator_sid().map_err(|_| Failure::Refused)? != approval.operator_sid {
        return Err(Failure::Refused);
    }
    let root = HeldPolicyRoot::open().map_err(|_| Failure::Refused)?;
    if root.owner != approval.operator_sid { return Err(Failure::Refused); }
    if let Some(reused) = incumbent(&root, &approval, &row)? { return Ok(reused); }

    let (destination, real_destination) = {
        let parent = root.directory().map_err(|_| Failure::Refused)?;
        let name = slot_name(&approval.route);
        (parent.path.join(OsStr::new(&name)), parent.real.join(OsStr::new(&name)))
    };
    let mut stage = Stage::create(&root)?;
    if let Err(error) = stage.write_exact(&row) {
        stage.retire()?;
        return Err(error);
    }
    // Never retry a rename. Immediately disarm automatic retirement after a
    // success: an unconfirmed final slot is not a staging object to delete.
    let moved = match rename_on_handle(&stage.file, &destination) {
        Ok(moved) => moved,
        Err(error) => { stage.retire()?; return Err(error); }
    };
    if moved {
        stage.retire_on_drop = false;
        stage.require_at(&real_destination)?;
        if read_row(&stage.file).map_err(|_| Failure::Unconfirmed)? != row { return Err(Failure::Unconfirmed); }
        stage.require_at(&real_destination)?;
        return Ok(AccountApprovalWrite::Recorded);
    }

    // On a rename failure, retire only a proven still-staged object and
    // accept a competitor only by a new verified exact incumbent read.
    stage.retire()?;
    incumbent(&root, &approval, &row)?.ok_or(Failure::Unconfirmed)
}
