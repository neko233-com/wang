// Test adapter only, included inside windows_job. This fixed handshake is
// NOT a native PE protocol and does not authenticate or decode case records.
// Only the private Rust fixture in this same test executable uses it.
use super::*;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Storage::FileSystem::WriteFile;
use windows_sys::Win32::System::Threading::TerminateProcess;

pub(crate) const CHILD: &str =
    "--exact native_test::receipt::transport::w3b_control_child --ignored --nocapture --test-threads=1";
pub(crate) const PROBE: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const BUDGET: Duration = Duration::from_secs(6);
const BOOT: usize = 16;
const PIPE_SIZE: u32 = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Mode {
    Normal,
    ShortStorage,
    LongExpected,
    FewFragments,
    RefuseBeforeResume,
}

// Neither launcher arguments nor environment variables supply handles.
// All three read ends, the Job and the bootstrap writer stay private
// to the supervisor.
pub(super) struct Ports {
    input: OwnedHandle,
    output: OwnedHandle,
}

impl Ports {
    pub(super) fn allowlist(&self, stdout: HANDLE, stderr: HANDLE) -> Vec<HANDLE> {
        vec![self.input.as_raw_handle(), stdout, stderr, self.output.as_raw_handle()]
    }
}

pub(super) struct Drain {
    bootstrap: Option<OwnedHandle>,
    packet: [u8; BOOT],
    member: bool,
    stream: Stream,
    fragments: usize,
    overflow: bool,
    mode: Mode,
}

impl Drain {
    fn subscribe(mode: Mode) -> io::Result<(Self, Ports)> {
        let (stream, output) = Stream::pipe()?;
        let (mut read, mut write) = (null_mut(), null_mut());
        // SAFETY: private pipe, one bootstrap writer. No caller data and
        // no work that waits on the child before Job enrollment.
        let (input, writer) = unsafe {
            check(CreatePipe(&mut read, &mut write, null(), PIPE_SIZE))?;
            (OwnedHandle::from_raw_handle(read), OwnedHandle::from_raw_handle(write))
        };
        let mut packet = [0; BOOT];
        packet[4..8].copy_from_slice(&(BOOT as u32).to_le_bytes());
        packet[8..].copy_from_slice(&(output.as_raw_handle() as usize).to_le_bytes());
        let drain = Self {
            bootstrap: Some(writer),
            packet,
            member: false,
            stream,
            fragments: 0,
            overflow: false,
            mode,
        };
        Ok((drain, Ports { input, output }))
    }

    pub(super) fn admitted(&mut self, pid: u32) -> io::Result<()> {
        self.member = true;
        let writer = self.bootstrap.take().ok_or_else(|| io::Error::other("duplicate admission"))?;
        if self.mode == Mode::RefuseBeforeResume {
            return Err(io::Error::other("test refusal before resume"));
        }
        self.packet[..4].copy_from_slice(&pid.to_le_bytes());
        // The only write: 16 bytes into a fresh, empty 4096-byte pipe, after
        // suspended Job membership is confirmed. Close before ResumeThread.
        write_once(writer.as_raw_handle(), &self.packet)
    }

    pub(super) fn pump(&mut self) -> io::Result<bool> {
        // Force fragmentation even for a single child write. Continue
        // draining after overflow without retaining the excess. Never
        // starve the two raw streams or the existing execution deadline.
        let read = self.stream.pump(&mut [0; 3])?;
        if read {
            let max = if self.mode == Mode::ShortStorage { 8 } else { PROBE.len() };
            let fragments = if self.mode == Mode::FewFragments { 2 } else { PROBE.len() };
            self.fragments = self.fragments.saturating_add(1).min(fragments + 1);
            self.overflow |= self.fragments > fragments || self.stream.bytes.len() > max;
            self.stream.bytes.truncate(max);
        }
        Ok(read)
    }

    pub(super) fn done(&self) -> bool {
        self.stream.done
    }

    fn exact(&self) -> bool {
        let len = PROBE.len() + usize::from(self.mode == Mode::LongExpected);
        self.stream.eof && !self.overflow && self.stream.bytes.len() == len
    }
}

fn write_once(handle: HANDLE, bytes: &[u8; 16]) -> io::Result<()> {
    let mut written = 0;
    // SAFETY: one synchronous write from a fixed buffer to the private pipe.
    unsafe {
        check(WriteFile(handle, bytes.as_ptr(), 16, &mut written, null_mut()))?;
    }
    if written != 16 {
        return Err(io::Error::other("short fixture write"));
    }
    Ok(())
}

pub(crate) struct Observation {
    pub(crate) capture: Capture,
    pub(crate) admitted: bool,
    pub(crate) active: Option<u32>,
    pub(crate) eof: [bool; 3],
    pub(crate) fragments: usize,
    pub(crate) overflow: bool,
    pub(crate) bytes: Vec<u8>,
}

pub(crate) fn observe(mode: Mode) -> io::Result<Observation> {
    let job = Job::new()?;
    let (stdout, out) = Stream::pipe()?;
    let (stderr, err) = Stream::pipe()?;
    let (drain, ports) = Drain::subscribe(mode)?;
    let exe = std::env::current_exe()?;
    let mut image = Image::new(&exe);
    image.tail = CHILD;
    image.fixture = Some(&ports);
    // Perform fallible preparation and allocate before creation. On creation
    // error, RAII closes all pipe ends and the private kill-on-close Job.
    let buf = vec![0; 64 * 1024];
    let (process, thread, root_id) = image.create(&job, out, err)?;
    drop(ports);
    let mut child = Running { job, process, stdout, stderr, buf, probe: Some(drain) };
    let mut issues = Vec::new();
    if let Err(e) = child.drive(thread, root_id, Some(BUDGET)) {
        issues.push(e.to_string());
        let probe = child.probe.as_mut().unwrap();
        drop(probe.bootstrap.take());
        if !probe.member {
            // The process is still suspended. Use only the owned, original
            // process handle if membership was not positively established.
            // SAFETY: CreateProcessW returned this live handle above.
            if let Err(e) = check(unsafe { TerminateProcess(child.process.as_raw_handle(), 1) }) {
                issues.push(format!("cannot stop suspended fixture: {e}"));
            }
        }
        if let Err(e) = child.job.terminate() {
            issues.push(format!("cannot terminate fixture Job: {e}"));
        }
    }
    let status = child.reap(&mut issues);
    let active = child.job.active().ok();
    let probe = child.probe.unwrap();
    let eof = [child.stdout.eof, child.stderr.eof, probe.stream.eof];
    if status.is_none() || active != Some(0) || eof != [true; 3] {
        issues.push("incomplete fixture cleanup".into());
    }
    if !probe.exact() {
        issues.push("incomplete or oversized fixture control".into());
    }
    Ok(Observation {
        capture: Capture {
            status,
            stdout: child.stdout.bytes,
            stderr: child.stderr.bytes,
            issues,
        },
        admitted: probe.member,
        active,
        eof,
        fragments: probe.fragments,
        overflow: probe.overflow,
        bytes: probe.stream.bytes,
    })
}

// Only the ignored Rust test child calls this helper. No handle is opened
// by name or imported from a command-line argument or environment variable.
pub(crate) fn write_probe() -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_PIPE};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let invalid = || io::Error::other("missing private fixture bootstrap");
    let expected = CHILD.split_ascii_whitespace().map(std::ffi::OsString::from);
    if !std::env::args_os().skip(1).eq(expected) {
        return Err(invalid());
    }
    let input = io::stdin().as_raw_handle();
    let mut packet = [0; BOOT];
    let mut member = 0;
    let mut available = 0;
    let mut read = 0;
    // SAFETY: query only the current test process and its stdin; never
    // block waiting for an interactive or missing bootstrap.
    unsafe {
        check(IsProcessInJob(GetCurrentProcess(), null_mut(), &mut member))?;
        if member == 0 || GetFileType(input) != FILE_TYPE_PIPE {
            return Err(invalid());
        }
        check(PeekNamedPipe(input, null_mut(), 0, null_mut(), &mut available, null_mut()))?;
        if available as usize != packet.len() {
            return Err(invalid());
        }
        check(ReadFile(input, packet.as_mut_ptr(), BOOT as u32, &mut read, null_mut()))?;
        if read as usize != BOOT
            || PeekNamedPipe(input, null_mut(), 0, null_mut(), &mut available, null_mut()) != 0
            || io::Error::last_os_error().raw_os_error() != Some(ERROR_BROKEN_PIPE as i32)
        {
            return Err(invalid());
        }
    }
    if packet[..4] != std::process::id().to_le_bytes() || packet[4..8] != (BOOT as u32).to_le_bytes() {
        return Err(invalid());
    }
    let output = usize::from_le_bytes(packet[8..].try_into().unwrap()) as HANDLE;
    let stdio = [input, io::stdout().as_raw_handle(), io::stderr().as_raw_handle()];
    if output.is_null() || output == INVALID_HANDLE_VALUE || stdio.contains(&output) {
        return Err(invalid());
    }
    // SAFETY: the private parent passed a dedicated pipe. Use only a
    // borrowed OS handle, never transfer ownership of a raw input word.
    // Prevent onward inheritance; the test process exit closes its end.
    unsafe {
        if GetFileType(output) != FILE_TYPE_PIPE {
            return Err(invalid());
        }
        check(SetHandleInformation(output, HANDLE_FLAG_INHERIT, 0))?;
    }
    write_once(output, &PROBE)
}
