//! Existing-only Win64 namespace issuer. The bytes/path of an offline
//! bundle, a policy row and an environment setting cannot approve a store.
//! No provisioning, ACL repair, same-user defense or revocation of earlier
//! handles is implied. Account, Administrators and SYSTEM remain trusted.
use super::{fixed_ntfs, identify, invalid, local_syntax, physical_path,
    require_physically_disjoint, HeldDir, Id, StoreRootConfig, LEASES, PRIVATE_RACE};
use crate::{
    manifest::portable_release::account_policy::{current_account_sid, check_owned_directory_acl},
    project::LocalWorkspaceRoot,
};
use std::{
    ffi::{OsStr, OsString}, fs::File, io,
    os::windows::{ffi::{OsStrExt, OsStringExt}, fs::OpenOptionsExt},
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
};

const REFUSED: &str = "configured module store is not an existing protected account namespace";
const MAX_DIRS: usize = 32;
const OPEN_NO_RECALL: u32 = 0x0010_0000;

fn refused() -> io::Error { invalid(REFUSED) }

fn components(path: &Path) -> io::Result<(u16, Vec<OsString>)> {
    // Read literal UTF-16. Path::components alone can erase '.' and repeated
    // separators before the approved reader sees the actual configuration.
    let raw: Vec<u16> = path.as_os_str().encode_wide().take(201).collect();
    let raw = raw.strip_prefix(&[92, 92, 63, 92]).unwrap_or(&raw);
    let [drive @ 65..=90, 58, 92, names @ ..] = raw else { return Err(refused()); };
    let mut steps = Vec::new();
    for part in names.split(|&c| c == 92) {
        let Some(end) = part.last().copied() else { return Err(refused()); };
        if steps.len() == MAX_DIRS || part.len() > 128 || matches!(end, 32 | 46)
            || part.iter().any(|&c| c < 32 || matches!(c, 34 | 42 | 47 | 58 | 60 | 62 | 63 | 124))
        { return Err(refused()); }
        let utf8 = String::from_utf16(part).map_err(|_| refused())?;
        let stem = utf8.split('.').next().ok_or_else(refused)?.trim_end_matches(' ').to_ascii_uppercase();
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$")
            || stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"))
                .is_some_and(|n| matches!(n, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}"))
        { return Err(refused()); }
        steps.push(OsString::from_wide(part));
    }
    Ok((*drive, steps))
}

fn open_read_control(path: &Path) -> io::Result<File> {
    // FILE_GENERIC_READ includes READ_CONTROL, and only READ sharing is
    // admitted. No DELETE/WRITE share, implicit recall, or following a link.
    File::options().read(true).share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT | OPEN_NO_RECALL)
        .open(path)
}

struct HeldAclDir {
    ordinary: HeldDir,
    physical: PathBuf,
    strict: bool,
}

impl HeldAclDir {
    fn open(path: PathBuf, strict: bool, sid: &[u8]) -> io::Result<Self> {
        let file = open_read_control(&path)?;
        let id = identify(&file, true)?;
        let physical = physical_path(&file)?;
        require_exact_dos_path(&file, &path)?;
        check_owned_directory_acl(&file, sid, strict).map_err(|_| refused())?;
        Ok(Self { ordinary: HeldDir { path, file, id }, physical, strict })
    }

    fn check(&self, sid: &[u8]) -> io::Result<()> {
        let live = Self::open(self.ordinary.path.clone(), self.strict, sid)?;
        if live.ordinary.id != self.ordinary.id || live.physical != self.physical
            || identify(&self.ordinary.file, true)? != self.ordinary.id
            || physical_path(&self.ordinary.file)? != self.physical
        { return Err(invalid(PRIVATE_RACE)); }
        require_exact_dos_path(&self.ordinary.file, &self.ordinary.path)?;
        check_owned_directory_acl(&self.ordinary.file, sid, self.strict).map_err(|_| refused())
    }
}

fn require_exact_dos_path(file: &File, expected: &Path) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut raw = [0u16; 256];
    // SAFETY: the live handle and writable bounded buffer are borrowed.
    // A normalized DOS-volume name must match the original canonical root.
    let n = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), raw.as_mut_ptr(), raw.len() as u32, 0) } as usize;
    if n == 0 || n >= raw.len() || !expected.as_os_str().encode_wide().eq(raw[..n].iter().copied()) {
        return Err(refused());
    }
    Ok(())
}

fn actual_child(parent: &HeldAclDir, child: &HeldAclDir, name: &OsStr) -> io::Result<()> {
    if child.ordinary.id.volume != parent.ordinary.id.volume
        || child.physical != parent.physical.join(name)
        || child.ordinary.id == parent.ordinary.id
    { return Err(refused()); }
    Ok(())
}

/// Opaque proof over the original configured store and its lease parent.
/// Only this resolver constructs it; no path or pre-approved claim can.
pub(super) struct ApprovedPrivateStoreRoot {
    account: Vec<u8>,
    ancestors: Vec<HeldAclDir>,
    root: HeldAclDir,
    leases: HeldAclDir,
}

impl ApprovedPrivateStoreRoot {
    pub(super) fn open(
        config: &StoreRootConfig, project: &LocalWorkspaceRoot,
    ) -> io::Result<(Self, Vec<HeldDir>)> {
        let (drive, children) = components(config.requested_directory())?;
        local_syntax(config.requested_directory())?;
        let account = current_account_sid().map_err(|_| refused())?;
        let mut path = PathBuf::from(OsString::from_wide(&[92, 92, 63, 92, drive, 58, 92]));
        let volume = HeldAclDir::open(path.clone(), false, &account)?;
        fixed_ntfs(&volume.ordinary.file)?;
        // A SUBST drive reports a path below the real fixed volume root.
        if volume.physical.components().count() != 2 { return Err(refused()); }
        let mut ancestors = vec![volume];
        let (last, parents) = children.split_last().ok_or_else(refused)?;
        for name in parents {
            path.push(name);
            let next = HeldAclDir::open(path.clone(), false, &account)?;
            actual_child(ancestors.last().ok_or_else(refused)?, &next, name)?;
            ancestors.push(next);
        }
        path.push(last);
        let root = HeldAclDir::open(path.clone(), true, &account)?;
        actual_child(ancestors.last().ok_or_else(refused)?, &root, last)?;
        let held_project = require_physically_disjoint(
            ancestors.iter().map(|part| &part.ordinary).chain([&root.ordinary]), project,
        )?;
        let leases = HeldAclDir::open(path.join(LEASES), true, &account)?;
        actual_child(&root, &leases, OsStr::new(LEASES))?;
        let result = Self { account, ancestors, root, leases };
        result.check()?;
        Ok((result, held_project))
    }

    pub(super) fn root(&self) -> &HeldDir { &self.root.ordinary }
    pub(super) fn leases(&self) -> &HeldDir { &self.leases.ordinary }

    pub(super) fn check(&self) -> io::Result<()> {
        if current_account_sid().map_err(|_| refused())? != self.account { return Err(refused()); }
        for part in self.ancestors.iter().chain([&self.root, &self.leases]) {
            part.check(&self.account)?;
        }
        Ok(())
    }

    fn lineage(&self) -> impl Iterator<Item = &HeldDir> {
        self.ancestors.iter().map(|part| &part.ordinary).chain([&self.root.ordinary])
    }

    pub(super) fn hold_project(&self, project: &LocalWorkspaceRoot) -> io::Result<Vec<HeldDir>> {
        require_physically_disjoint(self.lineage(), project)
    }

    // Account policy and bundle already hold their own native handles. Do
    // not turn either into a new locator or expose any store path to either.
    pub(super) fn require_disjoint_directory(&self, other: &File) -> io::Result<()> {
        let id: Id = identify(other, true)?;
        let path = physical_path(other)?;
        if super::physical_prefix(&self.root.physical, &path)
            || super::physical_prefix(&path, &self.root.physical)
            || (path.components().next() == self.root.physical.components().next()
                && self.lineage().any(|part| part.id == id))
        { return Err(refused()); }
        Ok(())
    }
}
