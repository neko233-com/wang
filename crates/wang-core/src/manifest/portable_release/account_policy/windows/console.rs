//! Dedicated attached-console intake. A console gate and typed challenge
//! prevent indirect and accidental approval; they do not attest a human or
//! isolate a malicious process belonging to the same Windows account.
use super::operator_sid;
use super::super::{
    ConfirmedOperatorApproval, ConfirmedPolicySetup, GitModuleRoute, ModuleTrustError as Failure,
    PortableHttpsOrigin,
};
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE},
    Security::{GetTokenInformation, TokenSessionId, TOKEN_QUERY},
    Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG},
    Storage::FileSystem::{CreateFileW, GetFileType, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_CHAR, OPEN_EXISTING},
    System::{
        Console::{
            GetConsoleMode, GetConsoleProcessList, GetStdHandle, ReadConsoleW, WriteConsoleW,
            ENABLE_ECHO_INPUT, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT,
            STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
        },
        Threading::{GetCurrentProcess, GetCurrentProcessId, OpenProcessToken},
    },
};

type Result<T> = std::result::Result<T, Failure>;
const COOKED: u32 = ENABLE_LINE_INPUT | ENABLE_PROCESSED_INPUT | ENABLE_ECHO_INPUT;
const INPUT: &[u16] = &[67, 79, 78, 73, 78, 36, 0]; // CONIN$
const OUTPUT: &[u16] = &[67, 79, 78, 79, 85, 84, 36, 0]; // CONOUT$
const LINE: usize = 516;

fn current_local_session() -> Result<u32> {
    // SAFETY: query-only real process token, valid handles closed by
    // OwnedHandle. TokenSessionId is a fixed DWORD from the OS.
    unsafe {
        let mut raw = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) == 0 || raw.is_null() {
            return Err(Failure::AttachedConsoleRequired);
        }
        let token = OwnedHandle::from_raw_handle(raw);
        let mut session = 0u32;
        let mut actual = 0u32;
        if GetTokenInformation(token.as_raw_handle(), TokenSessionId, (&mut session as *mut u32).cast(),
            4, &mut actual) == 0 || actual != 4 || session == 0
        { return Err(Failure::AttachedConsoleRequired); }
        Ok(session)
    }
}

fn console_mode(handle: HANDLE, cooked: bool) -> bool {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE { return false; }
    let mut mode = 0;
    // SAFETY: only a valid standard/owned handle and writable mode output.
    (unsafe { GetFileType(handle) == FILE_TYPE_CHAR && GetConsoleMode(handle, &mut mode) != 0 })
        && (!cooked || mode & COOKED == COOKED)
}

fn attached() -> Result<[HANDLE; 3]> {
    let mut processes = [0u32; 64];
    // SAFETY: bounded native buffer and borrowed standard handles.
    let (count, own, handles) = unsafe {
        (GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) as usize,
            GetCurrentProcessId(), [GetStdHandle(STD_INPUT_HANDLE), GetStdHandle(STD_OUTPUT_HANDLE),
                GetStdHandle(STD_ERROR_HANDLE)])
    };
    if count == 0 || count > processes.len() || !processes[..count].contains(&own)
        || !console_mode(handles[0], true) || !console_mode(handles[1], false)
        || !console_mode(handles[2], false)
    { return Err(Failure::AttachedConsoleRequired); }
    Ok(handles)
}

fn open_device(device: &[u16], cooked: bool) -> Result<OwnedHandle> {
    // SAFETY: only fixed NUL-terminated console device names, no caller
    // locators, inherited handles or console allocation/mode changes.
    let access = GENERIC_READ | if cooked { 0 } else { GENERIC_WRITE };
    let raw = unsafe { CreateFileW(device.as_ptr(), access,
        FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut()) };
    if raw.is_null() || raw == INVALID_HANDLE_VALUE { return Err(Failure::AttachedConsoleRequired); }
    let held = unsafe { OwnedHandle::from_raw_handle(raw) };
    if !console_mode(held.as_raw_handle(), cooked) { return Err(Failure::AttachedConsoleRequired); }
    Ok(held)
}

struct Console {
    standard: [HANDLE; 3],
    input: OwnedHandle,
    output: OwnedHandle,
    session: u32,
}

impl Console {
    fn open() -> Result<Self> {
        let standard = attached()?;
        let session = current_local_session()?;
        let input = open_device(INPUT, true)?;
        let output = open_device(OUTPUT, false)?;
        let result = Self { standard, input, output, session };
        result.recheck()?;
        Ok(result)
    }

    fn recheck(&self) -> Result<()> {
        if self.standard != attached()? || self.session != current_local_session()?
            || !console_mode(self.input.as_raw_handle(), true)
            || !console_mode(self.output.as_raw_handle(), false)
        { return Err(Failure::AttachedConsoleRequired); }
        Ok(())
    }

    fn show(&self, text: &str) -> Result<()> {
        self.recheck()?;
        let output: Vec<u16> = text.encode_utf16().take(2049).collect();
        if output.is_empty() || output.len() > 2048 { return Err(Failure::InputRefused); }
        let mut actual = 0;
        // SAFETY: read-only bounded output into the held console only.
        if unsafe { WriteConsoleW(self.output.as_raw_handle(), output.as_ptr(), output.len() as u32,
            &mut actual, null()) } == 0 || actual as usize != output.len()
        { return Err(Failure::AttachedConsoleRequired); }
        Ok(())
    }

    fn line(&self, text: &str, limit: usize) -> Result<String> {
        self.show(text)?;
        let mut line = [0u16; LINE];
        let mut actual = 0;
        // SAFETY: live console input in its existing cooked mode,
        // plus a bounded writable UTF-16 buffer. No generic stdin reader.
        if unsafe { ReadConsoleW(self.input.as_raw_handle(), line.as_mut_ptr().cast(),
            line.len() as u32, &mut actual, null()) } == 0 || actual == 0
        { return Err(Failure::Cancelled); }
        if actual as usize >= line.len() { return Err(Failure::InputRefused); }
        let units = line[..actual as usize].strip_suffix(&[13, 10]).ok_or(Failure::InputRefused)?;
        if units.len() > limit || !units.iter().all(|&unit| (32..=126).contains(&unit)) {
            return Err(Failure::InputRefused);
        }
        let exact: String = units.iter().map(|&unit| char::from(unit as u8)).collect();
        if exact == ":cancel" { return Err(Failure::Cancelled); }
        self.recheck()?;
        Ok(exact)
    }
}

fn challenge(action: &'static str) -> Result<String> {
    let mut bytes = [0u8; 6];
    // SAFETY: use only the system RNG and bounded output; this nonce keeps
    // queued/pasted inputs from being a prefilled final acknowledgement.
    if unsafe { BCryptGenRandom(null_mut(), bytes.as_mut_ptr(), bytes.len() as u32,
        BCRYPT_USE_SYSTEM_PREFERRED_RNG) } < 0
    { return Err(Failure::InputRefused); }
    Ok(format!("{action} {}", hex::encode(bytes)))
}

pub(super) fn confirm() -> Result<ConfirmedOperatorApproval> {
    let actor = operator_sid().map_err(|_| Failure::AttachedConsoleRequired)?;
    let terminal = Console::open()?;
    terminal.show("Approve one exact release for this Windows account only.\r\n\
        Use a release transcript fingerprint obtained separately from a trusted source.\r\n\
        Do not trust a fingerprint offered by the bundle you plan to import.\r\n\
        Nothing is downloaded, imported or enabled here. Type :cancel to stop.\r\n")?;
    let origin_text = terminal.line("Canonical HTTPS origin: ", 512)?;
    let origin = PortableHttpsOrigin::parse(&origin_text).map_err(|_| Failure::InputRefused)?;
    let subdir = terminal.line("Canonical package subdirectory (empty for repository root): ", 240)?;
    let module = terminal.line("Module name: ", 64)?;
    let version = terminal.line("Exact stable version: ", 62)?;
    let route = GitModuleRoute::new(origin, &subdir, &module, &version).map_err(|_| Failure::InputRefused)?;
    let expected = terminal.line("Independent release transcript SHA-256 (lowercase hex): ", 64)?;
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err(Failure::InputRefused);
    }
    let mut release_sha256 = [0u8; 32];
    hex::decode_to_slice(&expected, &mut release_sha256).map_err(|_| Failure::InputRefused)?;
    if release_sha256 == [0; 32] { return Err(Failure::InputRefused); }

    let ack = challenge("approve")?;
    terminal.show(&format!("\r\nApprove only the following exact release:\r\n\
        origin: {}\r\nsubdirectory: {}\r\nmodule: {}\r\nversion: {}\r\ntranscript: {expected}\r\n",
        route.origin().as_str(), if route.subdir().is_empty() { "(repository root)" } else { route.subdir() },
        route.module(), route.version()))?;
    let entered = terminal.line(&format!("To record it, type \"{ack}\": "), ack.len())?;
    if entered != ack { return Err(Failure::Cancelled); }
    terminal.recheck()?;
    if operator_sid().map_err(|_| Failure::AttachedConsoleRequired)? != actor {
        return Err(Failure::AttachedConsoleRequired);
    }
    Ok(ConfirmedOperatorApproval { route, release_sha256, operator_sid: actor })
}

pub(super) fn confirm_setup() -> Result<ConfirmedPolicySetup> {
    let actor = operator_sid().map_err(|_| Failure::AttachedConsoleRequired)?;
    let terminal = Console::open()?;
    terminal.show("Create the fixed private release-approval directory for this Windows account.\r\n\
        Setup creates only an absent account policy directory; an existing directory is not adopted or changed.\r\n\
        No store, release approval, import or project is changed here. Type :cancel to stop.\r\n")?;
    let ack = challenge("setup")?;
    let entered = terminal.line(&format!("To create it, type \"{ack}\": "), ack.len())?;
    if entered != ack { return Err(Failure::Cancelled); }
    terminal.recheck()?;
    if operator_sid().map_err(|_| Failure::AttachedConsoleRequired)? != actor {
        return Err(Failure::AttachedConsoleRequired);
    }
    Ok(ConfirmedPolicySetup { operator_sid: actor })
}
