//! Fixed, existing-only account policy custody. No provisioning, account
//! selection, resolver, store setting, import path or CLI reaches this by default.
use super::{GitModuleRoute, Refusal};
use sha2::{Digest, Sha256};
use std::{
    ffi::{c_void, OsString},
    fs::File,
    io::{Read, Seek, SeekFrom},
    os::windows::{ffi::{OsStrExt, OsStringExt}, fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}},
    path::{Component, Path, PathBuf, Prefix},
    ptr::{null, null_mut},
};

use windows_sys::Win32::{
    Foundation::{GetLastError, LocalFree, ERROR_FILE_NOT_FOUND, ERROR_NO_TOKEN},
    Security::{
        GetSecurityDescriptorControl, GetSecurityDescriptorLength, GetTokenInformation,
        IsValidSecurityDescriptor, TokenUser, TOKEN_QUERY, TOKEN_USER,
        DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, SE_DACL_PROTECTED,
    },
    Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
    Storage::FileSystem::{
        GetDriveTypeW, GetFileInformationByHandle, GetFileType, GetFinalPathNameByHandleW,
        GetVolumeInformationByHandleW, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_TYPE_DISK,
        VOLUME_NAME_GUID,
    },
    System::{
        Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
        Threading::{GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken},
    },
    UI::Shell::{SHGetKnownFolderPath, FOLDERID_LocalAppData, KF_FLAG_DEFAULT_PATH, KF_FLAG_DONT_VERIFY},
};

const DIRECTORY: &str = "Wang.operator-policy-v1";
const MAX_SLOT: usize = 2048;
const SYSTEM: &[u8] = &[1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0];
const ADMIN: &[u8] = &[1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 32, 2, 0, 0];
const DENIED: Refusal = Refusal::Approval;
type Result<T> = std::result::Result<T, Refusal>;

fn view(data: &[u8], address: *const u8, length: usize) -> Result<&[u8]> {
    let offset = (address as usize).checked_sub(data.as_ptr() as usize).ok_or(DENIED)?;
    data.get(offset..offset.checked_add(length).ok_or(DENIED)?).ok_or(DENIED)
}

fn sid(data: &[u8], address: *const u8) -> Result<&[u8]> {
    let head = view(data, address, 8)?;
    if head[0] != 1 || head[1] > 15 { return Err(DENIED); }
    view(data, address, 8 + usize::from(head[1]) * 4)
}

fn operator_sid() -> Result<Vec<u8>> {
    // SAFETY: output handles are written by Win32; successful real tokens
    // are closed by OwnedHandle, not the thread/process pseudo-handles.
    unsafe {
        let mut thread = null_mut();
        if OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut thread) != 0 {
            if !thread.is_null() { drop(OwnedHandle::from_raw_handle(thread)); }
            return Err(DENIED); // never issue through an impersonated thread
        }
        if GetLastError() != ERROR_NO_TOKEN { return Err(DENIED); }
        let mut raw = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) == 0 || raw.is_null() {
            return Err(DENIED);
        }
        let token = OwnedHandle::from_raw_handle(raw);
        let mut block = [0usize; 64];
        let mut length = 0u32;
        if GetTokenInformation(token.as_raw_handle(), TokenUser, block.as_mut_ptr().cast(),
            std::mem::size_of_val(&block) as u32, &mut length) == 0
            || (length as usize) < std::mem::size_of::<TOKEN_USER>()
            || length as usize > std::mem::size_of_val(&block)
        { return Err(DENIED); }
        let user = &*block.as_ptr().cast::<TOKEN_USER>();
        let bytes = std::slice::from_raw_parts(block.as_ptr().cast(), length as usize);
        let exact = sid(bytes, user.User.Sid.cast())?;
        if exact == SYSTEM || exact == ADMIN { return Err(DENIED); }
        Ok(exact.to_vec())
    }
}

// Policy-free read-only primitives. They authorize no store, policy, path
// or bundle on their own; leaf/ancestor checks use this same exact ACL grammar.
pub(in crate::manifest) fn current_account_sid() -> Result<Vec<u8>> { operator_sid() }

pub(in crate::manifest) fn check_owned_directory_acl(file: &File, owner: &[u8], strict: bool) -> Result<()> {
    check_acl(file, owner, if strict { Role::PolicyDirectory } else { Role::Ancestor })
}

struct KnownFolder { drive: u16, children: Vec<OsString> }

fn fixed_known_folder() -> Result<KnownFolder> {
    // SAFETY: successful COM init is paired; the Shell supplies exactly one
    // NUL-terminated buffer using CoTaskMemAlloc. Never ask it to create or
    // validate a redirected directory; the exact default path is data only.
    let full = unsafe {
        let state = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        if state < 0 { return Err(DENIED); }
        let mut raw = null_mut();
        let status = SHGetKnownFolderPath(&FOLDERID_LocalAppData,
            (KF_FLAG_DEFAULT_PATH | KF_FLAG_DONT_VERIFY) as u32, null_mut(), &mut raw);
        let data = if status >= 0 && !raw.is_null() {
            (0..240).find(|&at| *raw.add(at) == 0)
                .map(|len| std::slice::from_raw_parts(raw, len).to_vec())
        } else { None };
        CoTaskMemFree(raw.cast());
        CoUninitialize();
        data.ok_or(DENIED)?
    };
    if full.len() < 4 || !matches!(full[0], 65..=90 | 97..=122) || full[1] != 58 || full[2] != 92 {
        return Err(DENIED);
    }
    let mut children = Vec::new();
    for name in full[3..].split(|&ch| ch == 92) {
        if name.is_empty() || name.len() > 128 || children.len() == 24
            || matches!(name.last().copied(), Some(32 | 46))
            || name.iter().any(|&ch| ch < 32 || matches!(ch, 34 | 42 | 47 | 58 | 60 | 62 | 63 | 124))
        { return Err(DENIED); }
        children.push(OsString::from_wide(name));
    }
    let drive = if (97..=122).contains(&full[0]) { full[0] - 32 } else { full[0] };
    if unsafe { GetDriveTypeW([drive, 58, 92, 0].as_ptr()) } != 3 { return Err(DENIED); }
    Ok(KnownFolder { drive, children })
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct FileId { volume: u32, index: u64 }

fn identity(file: &File, directory: bool) -> Result<FileId> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: file is a live borrowed handle and info has the pinned ABI.
    if unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK
        || unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
        || info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_SPARSE_FILE) != 0
        || (!directory && info.nNumberOfLinks != 1)
    { return Err(DENIED); }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    if index == 0 { return Err(DENIED); }
    Ok(FileId { volume: info.dwVolumeSerialNumber, index })
}

fn ntfs(file: &File) -> Result<()> {
    let mut label = [0u16; 16];
    let mut flags = 0;
    // SAFETY: only filesystem type and flag outputs are requested.
    if unsafe { GetVolumeInformationByHandleW(file.as_raw_handle(), null_mut(), 0,
        null_mut(), null_mut(), &mut flags, label.as_mut_ptr(), label.len() as u32) } == 0
        || label[..5] != [78, 84, 70, 83, 0] || flags & 8 == 0
    { return Err(DENIED); }
    Ok(())
}

fn physical(file: &File) -> Result<PathBuf> {
    let mut name = [0u16; 512];
    // SAFETY: bounded output from the normalized live handle (not a DOS alias).
    let size = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), name.as_mut_ptr(),
        name.len() as u32, VOLUME_NAME_GUID) } as usize;
    if size == 0 || size >= name.len() { return Err(DENIED); }
    let path = PathBuf::from(OsString::from_wide(&name[..size]));
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return Err(DENIED); };
    let Prefix::Verbatim(volume) = prefix.kind() else { return Err(DENIED); };
    let volume = volume.to_str().ok_or(DENIED)?;
    let guid = volume.strip_prefix("Volume{").and_then(|name| name.strip_suffix('}')).ok_or(DENIED)?;
    if guid.len() != 36 || !guid.bytes().enumerate().all(|(i, b)| {
        if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() }
    }) || parts.next() != Some(Component::RootDir)
        || !parts.all(|part| matches!(part, Component::Normal(_)))
    { return Err(DENIED); }
    Ok(path)
}

struct SecurityBlock(*mut c_void);
impl Drop for SecurityBlock {
    fn drop(&mut self) {
        // SAFETY: GetSecurityInfo transfers the one LocalAlloc descriptor.
        if !self.0.is_null() { unsafe { LocalFree(self.0); } }
    }
}

#[derive(Clone, Copy)]
enum Role { Ancestor, SetupParent, PolicyDirectory, PolicySlot }

fn check_acl(file: &File, owner_sid: &[u8], role: Role) -> Result<()> {
    let mut descriptor = SecurityBlock(null_mut());
    let mut owner = null_mut();
    let mut dacl = null_mut();
    let mut control = 0;
    let mut revision = 0;
    // SAFETY: native readback is from the live READ_CONTROL handle; all
    // subsequent variable-length owner/ACL/ACE reads are range-checked.
    let length = unsafe {
        let status = GetSecurityInfo(file.as_raw_handle(), SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, &mut owner,
            null_mut(), &mut dacl, null_mut(), &mut descriptor.0);
        if status != 0 || descriptor.0.is_null() || owner.is_null() || dacl.is_null()
            || IsValidSecurityDescriptor(descriptor.0) == 0
            || GetSecurityDescriptorControl(descriptor.0, &mut control, &mut revision) == 0
        { return Err(DENIED); }
        GetSecurityDescriptorLength(descriptor.0) as usize
    };
    if !(20..=64 * 1024).contains(&length) || revision != 1 || control & 0x8004 != 0x8004 {
        return Err(DENIED); // self-relative, present, non-NULL DACL
    }
    let data = unsafe { std::slice::from_raw_parts(descriptor.0.cast(), length) };
    let allowed = [owner_sid, ADMIN, SYSTEM];
    let found_owner = sid(data, owner.cast())?;
    let strict = matches!(role, Role::PolicyDirectory | Role::PolicySlot);
    if (strict && (found_owner != owner_sid || control & (SE_DACL_PROTECTED | 8) != SE_DACL_PROTECTED))
        || (!strict && !allowed.contains(&found_owner))
    { return Err(DENIED); }

    let acl_head = view(data, dacl.cast(), 8)?;
    let acl_bytes = u16::from_le_bytes([acl_head[2], acl_head[3]]) as usize;
    let ace_count = u16::from_le_bytes([acl_head[4], acl_head[5]]) as usize;
    if !matches!(acl_head[0], 2 | 4) || acl_bytes < 8 || ace_count > 128
        || (strict && ace_count != allowed.len())
    {
        return Err(DENIED);
    }
    let acl = view(data, dacl.cast(), acl_bytes)?;
    let mut rest = &acl[8..];
    let mut trustees = [false; 3];
    for _ in 0..ace_count {
        let [kind, flags, low, high, ..] = rest else { return Err(DENIED); };
        let size = u16::from_le_bytes([*low, *high]) as usize;
        if size < 16 || size % 4 != 0 || size > rest.len() || *flags & !0x1f != 0
            || !matches!(*kind, 0 | 1)
        { return Err(DENIED); } // only ordinary allow/deny ACEs, never conditional/object
        let (ace, tail) = rest.split_at(size);
        rest = tail;
        let mask = u32::from_le_bytes(ace[4..8].try_into().map_err(|_| DENIED)?);
        let trustee = sid(ace, ace[8..].as_ptr())?;
        if trustee.len() != size - 8 { return Err(DENIED); }
        let known = allowed.iter().position(|&sid| sid == trustee);
        if strict {
            let slot = known.ok_or(DENIED)?;
            let expected_flags = if matches!(role, Role::PolicyDirectory) { 3 } else { 0 };
            if *kind != 0 || *flags != expected_flags || mask != 0x001f01ff || trustees[slot] {
                return Err(DENIED);
            }
            trustees[slot] = true;
        } else {
            // Over-approximate actual authorization: a deny never confers
            // rights. Unknown effective grants may read/traverse or add a
            // distinct unused name, never change/delete this existing chain.
            const NON_CONTROLLING: u32 = 0xa01200af; // GR/GX, RC/sync, list/traverse/stat and add distinct leaves
            let harmless = if matches!(role, Role::SetupParent) { NON_CONTROLLING & !6 } else { NON_CONTROLLING };
            if *kind == 0 && *flags & 8 == 0 && known.is_none() && mask & !harmless != 0 {
                return Err(DENIED);
            }
        }
    }
    if strict && trustees.contains(&false) { return Err(DENIED); }
    Ok(())
}

struct Held {
    path: PathBuf,
    real: PathBuf,
    file: File,
    id: FileId,
    role: Role,
}

impl Held {
    fn open(path: PathBuf, role: Role, owner: &[u8]) -> Result<Self> {
        let is_dir = !matches!(role, Role::PolicySlot);
        let file = File::options().read(true).share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | if is_dir { FILE_FLAG_BACKUP_SEMANTICS } else { 0 })
            .open(&path).map_err(|_| DENIED)?;
        Self::from_file(path, role, owner, file)
    }

    fn from_file(path: PathBuf, role: Role, owner: &[u8], file: File) -> Result<Self> {
        let id = identity(&file, !matches!(role, Role::PolicySlot))?;
        let real = physical(&file)?;
        check_acl(&file, owner, role)?;
        Ok(Self { path, real, file, id, role })
    }

    fn recheck(&self, owner: &[u8]) -> Result<()> {
        let current = Self::open(self.path.clone(), self.role, owner)?;
        let is_dir = !matches!(self.role, Role::PolicySlot);
        if current.id != self.id || current.real != self.real
            || identity(&self.file, is_dir)? != self.id || physical(&self.file)? != self.real
        { return Err(DENIED); }
        check_acl(&self.file, owner, self.role)
    }
}

fn slot_name(route: &GitModuleRoute) -> String {
    let mut hash = Sha256::new();
    hash.update(b"wang-account-git-route-slot/1\0");
    for field in [route.origin().as_str(), route.subdir(), route.module(), route.version()] {
        hash.update((field.len() as u32).to_be_bytes());
        hash.update(field.as_bytes());
    }
    format!("{}.approval", hex::encode(hash.finalize()))
}

/// Existing default LocalAppData and its exact no-follow fixed NTFS
/// ancestry. A setup proof requests stronger write-control at its leaf.
struct HeldAccountParent {
    owner: Vec<u8>,
    ancestors: Vec<Held>,
}

impl HeldAccountParent {
    fn open(setup_owner: Option<&[u8]>) -> Result<Self> {
        let owner = operator_sid()?;
        if setup_owner.is_some_and(|expected| expected != owner.as_slice()) { return Err(DENIED); }
        let known = fixed_known_folder()?;
        let mut path = PathBuf::from(OsString::from_wide(&[92, 92, 63, 92, known.drive, 58, 92]));
        let root = Held::open(path.clone(), Role::Ancestor, &owner)?;
        ntfs(&root.file)?;
        // SUBST or any mapped drive with a real suffix is not a volume root.
        if root.real.components().count() != 2 { return Err(DENIED); }
        let volume = root.id.volume;
        let mut ancestors = vec![root];
        let count = known.children.len();
        if count == 0 { return Err(DENIED); }
        for (i, name) in known.children.into_iter().enumerate() {
            let role = if setup_owner.is_some() && i + 1 == count { Role::SetupParent } else { Role::Ancestor };
            path.push(&name);
            let held = Held::open(path.clone(), role, &owner)?;
            let parent = ancestors.last().ok_or(DENIED)?;
            if held.id.volume != volume || held.real != parent.real.join(&name) { return Err(DENIED); }
            ancestors.push(held);
        }
        let result = Self { owner, ancestors };
        result.recheck()?;
        Ok(result)
    }

    fn directory(&self) -> Result<&Held> { self.ancestors.last().ok_or(DENIED) }

    fn recheck(&self) -> Result<()> { check_lineage(&self.owner, &self.ancestors) }
}

fn check_lineage(owner: &[u8], ancestors: &[Held]) -> Result<()> {
    if operator_sid()?.as_slice() != owner { return Err(DENIED); }
    for dir in ancestors { dir.recheck(owner)?; }
    Ok(())
}

/// Protected existing per-account directory, verified independently of
/// any selected release. Neither caller path nor store settings are inputs.
struct HeldPolicyRoot {
    owner: Vec<u8>,
    ancestors: Vec<Held>,
}

impl HeldPolicyRoot {
    fn open() -> Result<Self> {
        let HeldAccountParent { owner, mut ancestors } = HeldAccountParent::open(None)?;
        let parent = ancestors.last().ok_or(DENIED)?;
        let held = Held::open(parent.path.join(DIRECTORY), Role::PolicyDirectory, &owner)?;
        if held.id.volume != parent.id.volume || held.real != parent.real.join(DIRECTORY) {
            return Err(DENIED);
        }
        ancestors.push(held);
        let result = Self { owner, ancestors };
        result.recheck()?;
        Ok(result)
    }

    fn directory(&self) -> Result<&Held> { self.ancestors.last().ok_or(DENIED) }

    fn recheck(&self) -> Result<()> { check_lineage(&self.owner, &self.ancestors) }

    /// Only a literal kernel FILE_NOT_FOUND under the reread parent admits
    /// absence. An unsafe entry, sharing refusal or missing parent is denial.
    fn try_slot(&self, route: &GitModuleRoute) -> Result<Option<Held>> {
        self.recheck()?;
        let root = self.directory()?;
        let name = slot_name(route);
        let path = root.path.join(&name);
        let file = match File::options().read(true).share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&path)
        {
            Ok(file) => file,
            Err(error) if error.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32) => {
                self.recheck()?;
                return Ok(None);
            }
            Err(_) => return Err(DENIED),
        };
        let slot = Held::from_file(path, Role::PolicySlot, &self.owner, file)?;
        if slot.id.volume != root.id.volume || slot.real != root.real.join(name) { return Err(DENIED); }
        self.recheck()?;
        Ok(Some(slot))
    }
}

fn read_row(handle: &File) -> Result<Vec<u8>> {
    let mut file = handle;
    let expected = file.metadata().map_err(|_| DENIED)?.len();
    if expected == 0 || expected > MAX_SLOT as u64 { return Err(DENIED); }
    file.seek(SeekFrom::Start(0)).map_err(|_| DENIED)?;
    let mut bytes = Vec::new();
    (&mut file).take(MAX_SLOT as u64 + 1).read_to_end(&mut bytes).map_err(|_| DENIED)?;
    if bytes.len() as u64 != expected || file.metadata().map_err(|_| DENIED)?.len() != expected {
        return Err(DENIED);
    }
    Ok(bytes)
}

/// One original no-write/delete-share file handle and its exact
/// nonredirectable account lineage, never caller-supplied authority.
pub(super) struct HeldPolicySlot {
    root: HeldPolicyRoot,
    slot: Held,
    route: GitModuleRoute,
}

impl HeldPolicySlot {
    pub(super) fn open(route: &GitModuleRoute) -> Result<Self> {
        let root = HeldPolicyRoot::open()?;
        let slot = root.try_slot(route)?.ok_or(DENIED)?;
        Ok(Self { root, slot, route: route.clone() })
    }

    fn recheck(&self) -> Result<()> {
        self.root.recheck()?;
        self.slot.recheck(&self.root.owner)
    }

    pub(super) fn require_separate_directory(
        &self, verify: impl FnOnce(&File) -> std::io::Result<()>,
    ) -> Result<()> {
        self.recheck()?;
        verify(&self.root.directory()?.file).map_err(|_| DENIED)?;
        self.recheck()
    }


    pub(super) fn require_separate_bundle_parent(&self, input: &File) -> Result<()> {
        self.recheck()?;
        let input_id = identity(input, true)?;
        let input_path = physical(input)?;
        let policy = self.root.directory()?;
        let contains = |root: &Path, child: &Path| {
            fn fold(unit: u16) -> u16 { if (65..=90).contains(&unit) { unit + 32 } else { unit } }
            let mut child = child.components();
            root.components().all(|part| child.next().is_some_and(|next|
                part.as_os_str().encode_wide().map(fold).eq(next.as_os_str().encode_wide().map(fold))))
        };
        if contains(&policy.real, &input_path) || contains(&input_path, &policy.real)
            || (input_path.components().next() == policy.real.components().next()
                && self.root.ancestors.iter().any(|part| part.id == input_id))
        { return Err(DENIED); }
        self.recheck()
    }

    pub(super) fn route(&self) -> &GitModuleRoute { &self.route }

    pub(super) fn read(&self) -> Result<Vec<u8>> {
        self.recheck()?;
        let bytes = read_row(&self.slot.file)?;
        self.recheck()?;
        Ok(bytes)
    }
}

mod console;
mod setup;
mod writer;

pub(super) fn confirm_setup_from_attached_console(
) -> std::result::Result<super::ConfirmedPolicySetup, super::ModuleTrustError> {
    console::confirm_setup()
}

pub(super) fn provision_confirmed_policy(
    approval: super::ConfirmedPolicySetup,
) -> std::result::Result<(), super::ModuleSetupError> {
    setup::create(approval)
}

pub(super) fn confirm_from_attached_console(
) -> std::result::Result<super::ConfirmedOperatorApproval, super::ModuleTrustError> {
    console::confirm()
}

pub(super) fn write_confirmed(
    approval: super::ConfirmedOperatorApproval,
) -> std::result::Result<super::AccountApprovalWrite, super::AccountApprovalWriteRefusal> {
    writer::write_confirmed(approval)
}
