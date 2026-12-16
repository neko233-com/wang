//! Actual file adapter for the tiny Win64 test-owned fixture only.
//! Its caller owns one canonical private local directory and all ancestors
//! throughout the test. Only cooperating holders access it. The lock pins
//! writer custody; it does not protect against hostile same-user file access.
//! No filesystem/OS crash durability, interprocess restart or trust claim.

use super::{prepare, Lease, Outcome, PrepareError, Slot, Unavailable, RECORD_BYTES};
use crate::wanglib::{
    publisher::{activation_record::Authority, PublisherPolicy},
    ArchiveTarget,
};
use ring::{
    rand::{SecureRandom, SystemRandom},
    signature::{Ed25519KeyPair, KeyPair},
};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs::{self, File},
    io::{self, Read, Write},
    os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle},
    path::{Component, Path, PathBuf, Prefix},
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileInformationByHandle, GetFileType, MoveFileExW, BY_HANDLE_FILE_INFORMATION,
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_DISK,
    MOVEFILE_REPLACE_EXISTING,
};

const FRESH: &[u8] = b"WANG.fixture.fresh\x01";
const CURRENT: &str = "current";
const WRITER: &str = "writer";
pub(crate) const TINY: usize = 4096;

fn other(label: &str) -> io::Error { io::Error::other(label) }

fn wide(path: &OsStr) -> Vec<u16> { path.encode_wide().chain(Some(0)).collect() }

fn local_fixed(path: &Path) -> bool {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return false };
    let Prefix::VerbatimDisk(letter) = prefix.kind() else { return false };
    // Win32 DRIVE_FIXED == 3. A NUL-terminated drive root is live for the call.
    let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    parts.next() == Some(Component::RootDir)
        && parts.all(|part| matches!(part, Component::Normal(_)))
        && unsafe { GetDriveTypeW(root.as_ptr()) } == 3
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Id { volume: u32, file: u64 }

fn identify(file: &File, dir: bool) -> io::Result<Id> {
    let handle = file.as_raw_handle();
    // SAFETY: handle is borrowed from the live File; output is a POD struct.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileType(handle) } != FILE_TYPE_DISK
        || unsafe { GetFileInformationByHandle(handle, &mut info) } == 0
        || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != dir
        || (!dir && info.nNumberOfLinks != 1)
    {
        return Err(other("not a plain uniquely linked fixture file or directory"));
    }
    let file = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    if file == 0 { return Err(other("no fixture file identity")); }
    Ok(Id { volume: info.dwVolumeSerialNumber, file })
}

fn directory(path: &Path) -> io::Result<File> {
    File::options().read(true).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

fn read_file(path: &Path, volume: u32, max: usize) -> io::Result<Vec<u8>> {
    let file = File::options().read(true).share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    if identify(&file, false)?.volume != volume {
        return Err(other("not a same-volume fixture file"));
    }
    let mut bytes = Vec::new();
    file.take((max + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > max { return Err(other("oversized fixture file")); }
    Ok(bytes)
}

fn nonce() -> io::Result<String> {
    let mut bytes = [0u8; 12];
    SystemRandom::new().fill(&mut bytes).map_err(|_| other("fixture nonce unavailable"))?;
    Ok(hex::encode(bytes))
}

fn move_sibling(from: &Path, to: &Path, flags: u32) -> io::Result<()> {
    if from.parent().is_none() || from.parent() != to.parent() || from == to {
        return Err(other("fixture rename requires distinct siblings"));
    }
    let from = wide(from.as_os_str());
    let to = wide(to.as_os_str());
    // SAFETY: exact siblings in the caller-owned held root, NUL-terminated
    // buffers remain valid; no cross-volume copy flag, no deferred move.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), flags) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
}

#[derive(Default)]
enum Fault { #[default] None, BeforeReplace, AfterReplace }

pub(crate) struct FileLease<'r> {
    root: &'r Path,
    dir: File,
    dir_id: Id,
    writer: File,
    writer_id: Id,
    fault: Fault,
}

impl<'r> FileLease<'r> {
    pub(crate) fn writer_is_empty(&self) -> io::Result<bool> {
        self.check()?;
        Ok(self.writer.metadata()?.len() == 0)
    }

    pub(crate) fn acquire(root: &'r Path) -> io::Result<Self> {
        if !local_fixed(root) || root.canonicalize()? != root {
            return Err(other("fixture needs exact canonical local fixed-drive root"));
        }
        let dir = directory(root)?;
        let dir_id = identify(&dir, true)?;
        // OPEN_EXISTING, no alternate file and no implicit creation. This
        // handle shares no read/write/delete; subsequent callers must fail.
        let writer = File::options().read(true).share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(root.join(WRITER))?;
        let writer_id = identify(&writer, false)?;
        let lease = Self { root, dir, dir_id, writer, writer_id, fault: Fault::None };
        lease.check()?;
        Ok(lease)
    }

    fn check(&self) -> io::Result<()> {
        if self.root.canonicalize()? != self.root
            || identify(&self.dir, true)? != self.dir_id
            || identify(&directory(self.root)?, true)? != self.dir_id
            || identify(&self.writer, false)? != self.writer_id
            || self.writer_id.volume != self.dir_id.volume
        {
            return Err(other("fixture lease identity changed"));
        }
        Ok(())
    }

    fn read(&self, name: &str, max: usize) -> io::Result<Vec<u8>> {
        self.check()?;
        read_file(&self.root.join(name), self.dir_id.volume, max)
    }

    fn temp(&self, data: &[u8]) -> io::Result<Temp> {
        self.check()?;
        let path = self.root.join(format!("scratch-{}", nonce()?));
        let mut file = File::options().write(true).create_new(true).share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&path)?;
        let scratch = Temp(path); // only now own the exact newly created name
        let written = (|| {
            if identify(&file, false)?.volume != self.dir_id.volume {
                return Err(other("scratch is on another volume"));
            }
            file.write_all(data)?;
            file.sync_all()
        })();
        drop(file);
        written?;
        Ok(scratch)
    }
}

impl Lease for FileLease<'_> {
    fn slot(&mut self) -> Result<Slot, Unavailable> {
        let bytes = self.read(CURRENT, RECORD_BYTES).map_err(|_| Unavailable)?;
        if bytes.as_slice() == FRESH { return Ok(Slot::Fresh); }
        let record: [u8; RECORD_BYTES] = bytes.try_into().map_err(|_| Unavailable)?;
        if !record.starts_with(b"WANGACT\x01") { return Err(Unavailable); }
        Ok(Slot::Enrolled(record))
    }

    fn wire(&mut self, digest: &[u8; 32], max: usize) -> Result<Vec<u8>, Unavailable> {
        let bytes = self.read(&hex::encode(digest), max.min(TINY)).map_err(|_| Unavailable)?;
        if <[u8; 32]>::from(Sha256::digest(&bytes)) != *digest { return Err(Unavailable); }
        Ok(bytes)
    }

    fn stage(&mut self, digest: &[u8; 32], wire: &[u8]) -> Result<(), Unavailable> {
        if wire.len() > TINY || <[u8; 32]>::from(Sha256::digest(wire)) != *digest { return Err(Unavailable); }
        let name = hex::encode(digest);
        let path = self.root.join(&name);
        let verify = || match self.read(&name, TINY) {
            Ok(existing) if existing.as_slice() == wire => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            _ => Err(Unavailable),
        };
        if verify()? { return Ok(()); }
        let scratch = self.temp(wire).map_err(|_| Unavailable)?;
        self.check().map_err(|_| Unavailable)?;
        // No replacement flag; a preexisting name is never overwritten.
        let _reported = move_sibling(&scratch.0, &path, 0);
        if verify()? { Ok(()) } else { Err(Unavailable) }
    }

    fn replace(&mut self, expected: &Slot, next: &Slot) -> Result<(), Unavailable> {
        let Slot::Enrolled(next) = next else { return Err(Unavailable) };
        if &self.slot()? != expected { return Err(Unavailable); }
        let scratch = self.temp(next).map_err(|_| Unavailable)?;
        let fault = std::mem::take(&mut self.fault);
        if matches!(&fault, Fault::BeforeReplace) || &self.slot()? != expected {
            return Err(Unavailable);
        }
        move_sibling(&scratch.0, &self.root.join(CURRENT), MOVEFILE_REPLACE_EXISTING)
            .map_err(|_| Unavailable)?;
        if matches!(fault, Fault::AfterReplace) { Err(Unavailable) } else { Ok(()) }
    }
}

struct Fixture { root: PathBuf, owned: Vec<String>, _runner_root: File }

// The dedicated runner provisions this exact directory and retains
// custody of its ancestors. There is no TEMP fallback or implicit setup.
pub(crate) fn runner_root() -> io::Result<(PathBuf, File)> {
    let parent = std::env::var_os("WANG_TEST_ACTIVATION_FILE_DIR")
        .map(PathBuf::from).ok_or_else(|| other("WANG_TEST_ACTIVATION_FILE_DIR is required"))?;
    if !local_fixed(&parent)
        || parent.file_name() != Some(OsStr::new("wang-activation-file-runner"))
    {
        return Err(other("fixture requires exact canonical local wang-activation-file-runner directory"));
    }
    // Inspect the caller's supplied spelling and every rooted ancestor
    // before creating anything. Never follow a junction from this input.
    let ancestors: Vec<_> = parent.ancestors().filter(|path| path.has_root()).collect();
    for path in ancestors.into_iter().rev() {
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(other("fixture runner root or ancestor is reparse/not a directory"));
        }
    }
    let held = directory(&parent)?;
    let id = identify(&held, true)?;
    if parent.canonicalize()?.as_os_str() != parent.as_os_str()
        || identify(&directory(&parent)?, true)? != id
    {
        return Err(other("fixture runner directory identity changed"));
    }
    Ok((parent, held))
}

impl Fixture {
    fn new() -> io::Result<Self> {
        let (parent, held) = runner_root()?;
        if fs::read_dir(&parent)?.next().transpose()?.is_some() {
            return Err(other("single-process fixture runner directory is not empty"));
        }
        let root = parent.join(format!("wang-activation-fixture-{}", nonce()?));
        fs::create_dir(&root)?;
        let fixture = Self { root, owned: vec![CURRENT.into(), WRITER.into()], _runner_root: held };
        File::create_new(fixture.root.join(WRITER))?.sync_all()?;
        // CURRENT is deliberately absent until the test provisions it.
        Ok(fixture)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for name in &self.owned { let _ = fs::remove_file(self.root.join(name)); }
        let _ = fs::remove_dir(&self.root); // never recursive
    }
}

fn signed(key: &Ed25519KeyPair, seq: u64, image: u8) -> Vec<u8> {
    let mut bytes = b"WANG.publisher.snapshot\0".to_vec();
    bytes.extend_from_slice(&[1, 4, 6, 3]);
    bytes.extend_from_slice(&seq.to_le_bytes());
    bytes.extend_from_slice(&9u32.to_le_bytes());
    bytes.extend_from_slice(b"gamestableappWANGLIB\x01");
    bytes.push(image);
    let signature = key.sign(&bytes);
    bytes.extend_from_slice(signature.as_ref());
    bytes
}

#[test]
#[ignore = "writes tiny files only in explicitly provisioned WANG_TEST_ACTIVATION_FILE_DIR"]
fn tiny_file_slot_keeps_one_writer_and_reobserves_replace() {
    let mut fixture = Fixture::new().unwrap();
    let key = Ed25519KeyPair::from_seed_unchecked(&[56; 32]).unwrap();
    let public = key.public_key().as_ref().try_into().unwrap();
    let policy = PublisherPolicy::new(public, "game", "stable", ArchiveTarget::App).unwrap();
    let auth = Authority::Signed(&policy);
    let a = signed(&key, 41, b'A');
    let b = signed(&key, 42, b'B');
    for wire in [&a, &b] { fixture.owned.push(hex::encode(Sha256::digest(wire))); }
    {
        let mut lease = FileLease::acquire(&fixture.root).unwrap();
        assert!(FileLease::acquire(&fixture.root).is_err());
        assert_eq!(prepare(&mut lease, auth, &Slot::Fresh, &a).err(), Some(PrepareError::Unavailable));
    }
    let mut current = File::create_new(fixture.root.join(CURRENT)).unwrap();
    current.write_all(FRESH).unwrap();
    current.sync_all().unwrap();
    drop(current);
    let mut lease = FileLease::acquire(&fixture.root).unwrap();
    assert_eq!(prepare(&mut lease, auth, &Slot::Fresh, &a).unwrap().commit(), Outcome::Committed);
    let old = lease.slot().ok().unwrap();
    lease.fault = Fault::BeforeReplace;
    assert_eq!(prepare(&mut lease, auth, &old, &b).unwrap().commit(), Outcome::NotCommitted);
    assert!(lease.slot().ok().as_ref() == Some(&old));
    lease.fault = Fault::AfterReplace;
    assert_eq!(prepare(&mut lease, auth, &old, &b).unwrap().commit(), Outcome::Committed);
    let new = lease.slot().ok().unwrap();
    assert!(new != old);
    drop(lease);

    let mut reopened = FileLease::acquire(&fixture.root).unwrap();
    assert!(reopened.slot().ok().as_ref() == Some(&new));
    assert_eq!(prepare(&mut reopened, auth, &old, &b).err(), Some(PrepareError::StalePrior));
    assert_eq!(prepare(&mut reopened, auth, &new, &a).err(),
        Some(PrepareError::Refused(super::Refusal::NotNewer)));
}

// Unlike the single-process fixture above, these three selectors leave the
// shared runner's exact evidence in place. The runner starts a new libtest
// process per selector and removes its exact files only after the final EOF.
// The compiled test key, canned releases and named phase specify trusted
// expected record bytes independently of disk. This is test authority only.

const PHASE_ENV: &str = "WANG_TEST_ACTIVATION_FILE_PHASE";

struct Canned {
    a41: Vec<u8>,
    b42: Vec<u8>,
    a43: Vec<u8>,
}

impl Canned {
    fn new(key: &Ed25519KeyPair) -> Self {
        Self {
            a41: signed(key, 41, b'A'),
            b42: signed(key, 42, b'B'),
            a43: signed(key, 43, b'A'),
        }
    }
}

fn wire_digest(wire: &[u8]) -> [u8; 32] { Sha256::digest(wire).into() }

fn pinned(authority: Authority<'_>, wire: &[u8]) -> Slot {
    // Construct the trusted test expectation from compiled-in test data,
    // never by enrolling, advancing or hashing the current on-disk slot.
    let first = authority.recover(
        crate::wanglib::publisher::activation_record::Enrollment::Fresh, None, None,
    ).unwrap();
    Slot::Enrolled(first.propose(wire).unwrap().encode())
}

fn exact_ledger(lease: &mut FileLease<'_>, authority: Authority<'_>, expected: &Slot, wires: &[&[u8]]) {
    lease.check().unwrap();
    assert_eq!(lease.writer.metadata().unwrap().len(), 0);
    let mut names = vec![CURRENT.to_owned(), WRITER.to_owned()];
    names.extend(wires.iter().map(|wire| hex::encode(wire_digest(wire))));
    names.sort_unstable();
    // At most one extra entry is read, so a foreign or leftover name denies
    // the phase instead of being ignored/adopted/deleted by the fixture.
    let mut observed = fs::read_dir(lease.root).unwrap().take(names.len() + 1)
        .map(|entry| entry.unwrap().file_name().into_string().expect("plain fixture name"))
        .collect::<Vec<_>>();
    observed.sort_unstable();
    assert_eq!(observed, names);
    let actual = lease.slot().ok().expect("present valid runner slot");
    assert!(&actual == expected, "slot disagrees with compiled-in phase expectation");
    for wire in wires {
        assert_eq!(lease.wire(&wire_digest(wire), TINY).ok().as_deref(), Some(*wire));
    }
    assert!(super::recover(lease, authority, &actual).is_ok(),
        "stored slot and exact active wire did not reauthenticate");
}

fn expect_order_refusal(lease: &mut FileLease<'_>, authority: Authority<'_>, pin: &Slot, wire: &[u8]) {
    assert_eq!(prepare(lease, authority, pin, wire).err(),
        Some(PrepareError::Refused(super::Refusal::NotNewer)));
}

fn marker(phase: &str, expected: &Slot) {
    let Slot::Enrolled(bytes) = expected else { panic!("phase ended without an enrolled release") };
    println!("WANG_ACTIVATION_PHASE {phase} pid={} record_sha256={} wire_sha256={}",
        std::process::id(), hex::encode(wire_digest(bytes)), hex::encode(&bytes[80..]));
}

fn phase(
    name: &str,
    run: impl FnOnce(&mut FileLease<'_>, Authority<'_>, &Canned),
) {
    assert_eq!(std::env::var_os(PHASE_ENV).as_deref(), Some(OsStr::new(name)),
        "dedicated runner must explicitly select this one phase");
    let (root, _held) = runner_root().expect("validated preprovisioned phase root");
    let mut lease = FileLease::acquire(&root).expect("sole fixture writer over preprovisioned lock");
    let key = Ed25519KeyPair::from_seed_unchecked(&[56; 32]).unwrap();
    let public = key.public_key().as_ref().try_into().unwrap();
    let policy = PublisherPolicy::new(public, "game", "stable", ArchiveTarget::App).unwrap();
    run(&mut lease, Authority::Signed(&policy), &Canned::new(&key));
}

#[test]
#[ignore = "dedicated exact-selector cross-process fixture; leaves its tiny runner ledger"]
fn phase_1_install_b42() {
    phase("install-b42", |lease, auth, canned| {
        let a = pinned(auth, &canned.a41);
        let b = pinned(auth, &canned.b42);
        exact_ledger(lease, auth, &Slot::Fresh, &[]);
        assert_eq!(prepare(lease, auth, &Slot::Fresh, &canned.a41).unwrap().commit(), Outcome::Committed);
        exact_ledger(lease, auth, &a, &[&canned.a41]);
        assert_eq!(prepare(lease, auth, &a, &canned.b42).unwrap().commit(), Outcome::Committed);
        exact_ledger(lease, auth, &b, &[&canned.a41, &canned.b42]);
        marker("install-b42", &b);
    });
}

#[test]
#[ignore = "dedicated exact-selector cross-process fixture; leaves its tiny runner ledger"]
fn phase_2_reopen_b42_and_reissue_a43() {
    phase("reopen-b42-reissue-a43", |lease, auth, canned| {
        let b = pinned(auth, &canned.b42);
        let next = pinned(auth, &canned.a43);
        exact_ledger(lease, auth, &b, &[&canned.a41, &canned.b42]);
        expect_order_refusal(lease, auth, &b, &canned.a41);
        expect_order_refusal(lease, auth, &b, &canned.b42);
        exact_ledger(lease, auth, &b, &[&canned.a41, &canned.b42]);
        assert_eq!(prepare(lease, auth, &b, &canned.a43).unwrap().commit(), Outcome::Committed);
        exact_ledger(lease, auth, &next, &[&canned.a41, &canned.b42, &canned.a43]);
        marker("reopen-b42-reissue-a43", &next);
    });
}

#[test]
#[ignore = "dedicated exact-selector cross-process fixture; read-only following reissue"]
fn phase_3_reopen_a43() {
    phase("reopen-a43", |lease, auth, canned| {
        let next = pinned(auth, &canned.a43);
        let wires = [&canned.a41[..], &canned.b42[..], &canned.a43[..]];
        exact_ledger(lease, auth, &next, &wires);
        for wire in wires { expect_order_refusal(lease, auth, &next, wire); }
        exact_ledger(lease, auth, &next, &wires);
        marker("reopen-a43", &next);
    });
}
