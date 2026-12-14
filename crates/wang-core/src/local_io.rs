//! Private Windows dual-overlapped pipe probe. No Wang builtin or raw endpoint.

use std::{
    cell::{Cell, UnsafeCell},
    collections::BTreeMap,
    ffi::{c_char, c_void, CString},
    marker::PhantomPinned,
    pin::Pin,
    ptr,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

const INVALID: usize = usize::MAX;
const ERROR_IO_PENDING: u32 = 997;
const ERROR_NOT_FOUND: u32 = 1168;
const READ: usize = 1;
const WRITE: usize = 2;
const CONTROL: usize = 3;
const WAIT_TIMEOUT: u32 = 258;
const ERROR_IO_INCOMPLETE: u32 = 996;
const CAPACITY: usize = 32;

#[repr(C)]
#[derive(Default)]
struct Overlapped {
    internal: usize,
    high: usize,
    offset: [u32; 2],
    event: usize,
}

const _: () = assert!(std::mem::size_of::<Overlapped>() == 32);
const _: () = assert!(std::mem::align_of::<Overlapped>() == 8);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateNamedPipeA(
        name: *const c_char,
        access: u32,
        mode: u32,
        instances: u32,
        output: u32,
        input: u32,
        timeout: u32,
        security: *mut c_void,
    ) -> usize;
    fn CreateFileA(
        name: *const c_char,
        access: u32,
        share: u32,
        security: *mut c_void,
        creation: u32,
        flags: u32,
        template: usize,
    ) -> usize;
    fn GetNamedPipeClientProcessId(pipe: usize, pid: *mut u32) -> i32;
    fn GetNamedPipeServerProcessId(pipe: usize, pid: *mut u32) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn WaitForSingleObject(handle: usize, millis: u32) -> u32;
    fn CloseHandle(handle: usize) -> i32;
    fn GetLastError() -> u32;
    fn CreateEventA(attrs: *mut c_void, manual: i32, state: i32, name: *const c_char) -> usize;
    fn ReadFile(file: usize, buf: *mut c_void, len: u32, got: *mut u32, io: *mut Overlapped)
        -> i32;
    fn WriteFile(
        file: usize,
        buf: *const c_void,
        len: u32,
        put: *mut u32,
        io: *mut Overlapped,
    ) -> i32;
    fn GetOverlappedResult(file: usize, io: *mut Overlapped, bytes: *mut u32, wait: i32) -> i32;
    fn CancelIoEx(file: usize, io: *mut Overlapped) -> i32;
    fn CreateIoCompletionPort(file: usize, port: usize, key: usize, threads: u32) -> usize;
    fn GetQueuedCompletionStatus(
        port: usize,
        bytes: *mut u32,
        key: *mut usize,
        io: *mut *mut Overlapped,
        timeout: u32,
    ) -> i32;
    fn PostQueuedCompletionStatus(port: usize, bytes: u32, key: usize, io: *mut Overlapped) -> i32;
}

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(provider: usize, buf: *mut u8, len: u32, flags: u32) -> i32;
}

fn last_error() -> u32 {
    // No other OS call can replace the invoking thread's error before this.
    unsafe { GetLastError() }
}

struct Handle(usize);
impl Handle {
    fn new(raw: usize) -> Result<Self, u32> {
        if raw == 0 || raw == INVALID {
            Err(last_error())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub(crate) struct Endpoints {
    read: Handle,
    write: Handle,
}
impl Endpoints {
    pub(crate) fn local() -> Result<Self, u32> {
        let mut nonce = [0u8; 16];
        if unsafe { BCryptGenRandom(0, nonce.as_mut_ptr(), nonce.len() as u32, 2) } != 0 {
            return Err(31); // ERROR_GEN_FAILURE
        }
        let pid = unsafe { GetCurrentProcessId() };
        let mut label = format!(r"\\.\pipe\wang-private-local-{pid}-");
        use std::fmt::Write;
        for byte in nonce {
            write!(label, "{byte:02x}").unwrap();
        }
        let label = CString::new(label).unwrap();
        // Nothing is inheritable; no user path or endpoint name crosses this
        // API. First-instance + reject remote + authenticated peer PID.
        let read = Handle::new(unsafe {
            CreateNamedPipeA(
                label.as_ptr(),
                1 | 0x40000000 | 0x00080000,
                8,
                1,
                4096,
                4096,
                0,
                ptr::null_mut(),
            )
        })?;
        let write = Handle::new(unsafe {
            CreateFileA(
                label.as_ptr(),
                0x40000000,
                0,
                ptr::null_mut(),
                3,
                0x40000000,
                0,
            )
        })?;
        let (mut client, mut server) = (0, 0);
        let matched = unsafe {
            GetNamedPipeClientProcessId(read.0, &mut client) != 0
                && client == pid
                && GetNamedPipeServerProcessId(write.0, &mut server) != 0
                && server == pid
        };
        if !matched {
            return Err(5);
        } // ERROR_ACCESS_DENIED
        Ok(Self { read, write })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadCompletion {
    Byte(u8),
    Aborted,
    TimedOut,
    Unavailable,
    Failed(u32),
}

pub(crate) trait ReadTicket: Send + 'static {
    fn cancelled(&self) -> bool;
    fn finish(self, result: ReadCompletion);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ack {
    NotSubmitted,
    Queued,
    Pending,
    Complete(u32, u32),
}

struct Operation {
    io: UnsafeCell<Overlapped>,
    byte: UnsafeCell<u8>,
    event: Handle,
    ack: Cell<Ack>,
    cancel_sent: Cell<bool>,
}

impl Operation {
    fn new() -> Result<Self, u32> {
        let event = Handle::new(unsafe { CreateEventA(ptr::null_mut(), 1, 0, ptr::null()) })?;
        let io = Overlapped {
            event: event.0,
            ..Overlapped::default()
        };
        Ok(Self {
            io: UnsafeCell::new(io),
            byte: UnsafeCell::new(0),
            event,
            ack: Cell::new(Ack::NotSubmitted),
            cancel_sent: Cell::new(false),
        })
    }

    fn submit(&self, handle: &Handle, read: bool) -> Result<(), u32> {
        if self.ack.get() != Ack::Queued {
            return Ok(());
        }
        let ok = unsafe {
            if read {
                ReadFile(
                    handle.0,
                    self.byte.get().cast(),
                    1,
                    ptr::null_mut(),
                    self.io.get(),
                )
            } else {
                WriteFile(
                    handle.0,
                    self.byte.get().cast(),
                    1,
                    ptr::null_mut(),
                    self.io.get(),
                )
            }
        };
        if ok == 0 {
            let status = last_error();
            if status != ERROR_IO_PENDING {
                self.ack.set(Ack::Complete(status, 0)); // no kernel ownership was granted
                return Err(status);
            }
        }
        self.ack.set(Ack::Pending);
        Ok(())
    }

    fn cancel(&self, handle: &Handle) {
        if self.ack.get() == Ack::Queued {
            self.ack.set(Ack::NotSubmitted); // never passed to the OS
        }
        if self.ack.get() == Ack::Pending && !self.cancel_sent.get() {
            let accepted = unsafe { CancelIoEx(handle.0, self.io.get()) } != 0;
            if accepted || last_error() == ERROR_NOT_FOUND {
                // NOT_FOUND leaves acknowledgement pending: either packet or event must still win.
                self.cancel_sent.set(true);
            }
        }
    }

    fn recover(&self, handle: &Handle) -> bool {
        if self.ack.get() != Ack::Pending || unsafe { WaitForSingleObject(self.event.0, 0) } != 0 {
            return false;
        }
        let mut bytes = 0;
        let ok = unsafe { GetOverlappedResult(handle.0, self.io.get(), &mut bytes, 0) };
        let status = if ok != 0 { 0 } else { last_error() };
        if status == ERROR_IO_INCOMPLETE {
            return false; // no proof, retain the pin even if the event appears signalled
        }
        self.ack.set(Ack::Complete(status, bytes));
        true
    }
}

struct Pending<T> {
    ends: Endpoints,
    ticket: Option<T>,
    read: Operation,
    write: Operation,
    deadline: Instant,
    stop: Cell<Option<ReadCompletion>>,
    _pin: PhantomPinned,
}

impl<T: ReadTicket> Pending<T> {
    fn result(&self) -> Option<ReadCompletion> {
        if matches!(self.read.ack.get(), Ack::Queued | Ack::Pending)
            || matches!(self.write.ack.get(), Ack::Queued | Ack::Pending)
        {
            return None;
        }
        if let Some(status) = self.stop.get() {
            return Some(status);
        }
        match (self.read.ack.get(), self.write.ack.get()) {
            (Ack::Complete(0, 1), Ack::Complete(0, 1)) => {
                Some(ReadCompletion::Byte(unsafe { *self.read.byte.get() }))
            }
            _ => Some(ReadCompletion::Failed(31)),
        }
    }

    fn stop_if_due(&self, now: Instant, recovering: bool) {
        let reason = if self.ticket.as_ref().unwrap().cancelled() {
            Some(ReadCompletion::Aborted)
        } else if self.stop.get().is_some() {
            self.stop.get()
        } else if recovering {
            Some(ReadCompletion::Unavailable)
        } else if now >= self.deadline {
            Some(ReadCompletion::TimedOut)
        } else {
            None
        };
        if reason.is_some() {
            self.stop.set(reason);
            self.read.cancel(&self.ends.read);
            self.write.cancel(&self.ends.write);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReceiptCounts {
    pub(crate) read: usize,
    pub(crate) write: usize,
    pub(crate) recovered: usize,
}

#[test]
fn private_local_io_completes_only_after_both_ack_orders() {
    struct Unused;
    impl ReadTicket for Unused {
        fn cancelled(&self) -> bool {
            false
        }
        fn finish(self, _: ReadCompletion) {
            unreachable!()
        }
    }
    // This exercises only the release rule; the scheduler test verifies real packets.
    let request = Pending {
        ends: Endpoints::local().unwrap(),
        ticket: Some(Unused),
        read: Operation::new().unwrap(),
        write: Operation::new().unwrap(),
        deadline: Instant::now(),
        stop: Cell::new(None),
        _pin: PhantomPinned,
    };
    request.read.ack.set(Ack::Pending);
    request.write.ack.set(Ack::Pending);
    assert_eq!(request.result(), None);
    request.read.ack.set(Ack::Complete(0, 1));
    assert_eq!(request.result(), None);
    request.read.ack.set(Ack::Pending);
    request.write.ack.set(Ack::Complete(0, 1));
    assert_eq!(request.result(), None);
    request.read.ack.set(Ack::Complete(0, 1));
    assert_eq!(request.result(), Some(ReadCompletion::Byte(0)));
}

struct State<T> {
    port: Option<Handle>,
    thread: Option<thread::JoinHandle<()>>,
    running: bool,
    recovering: bool,
    wake_posted: bool,
    next_id: usize,
    operations: BTreeMap<usize, Pin<Box<Pending<T>>>>,
    active: usize, // remains charged through terminal publication
    count: ReceiptCounts,
    test_fault_after_submit: Option<usize>,
    test_ack_gate: Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>,
}

pub(crate) struct LocalReadService<T> {
    state: Mutex<State<T>>,
    idle: Condvar,
}

impl<T: ReadTicket> LocalReadService<T> {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                port: None,
                thread: None,
                running: false,
                recovering: false,
                wake_posted: false,
                next_id: 1,
                operations: BTreeMap::new(),
                active: 0,
                count: ReceiptCounts::default(),
                test_fault_after_submit: None,
                test_ack_gate: None,
            }),
            idle: Condvar::new(),
        })
    }

    pub(crate) fn start<U>(
        self: &Arc<Self>,
        time_budget: Duration,
        activate: impl FnOnce() -> (T, U),
    ) -> Result<(usize, U), u32> {
        let mut state = self.state.lock().expect("local read gate poisoned");
        if state.active >= CAPACITY {
            return Err(56); // ERROR_TOO_MANY_CMDS
        }
        if state.recovering {
            return Err(21); // ERROR_NOT_READY: no new I/O while the old kernel cohort drains
        }
        let id = state.next_id;
        state.next_id = id.checked_add(1).ok_or(56u32)?;
        let ends = Endpoints::local()?;
        let read = Operation::new()?;
        let write = Operation::new()?;
        if state.port.is_none() {
            if let Some(before) = state.thread.take() {
                before.join().unwrap();
            }
            let port = Handle::new(unsafe { CreateIoCompletionPort(INVALID, 0, 0, 1) })?;
            let service = self.clone();
            let raw = port.0;
            match thread::Builder::new()
                .name("wang-private-local-io".into())
                .spawn(move || service.run(raw))
            {
                Ok(worker) => state.thread = Some(worker),
                Err(_) => return Err(8), // ERROR_NOT_ENOUGH_MEMORY
            }
            state.port = Some(port);
            state.running = true;
        }
        let port = state.port.as_ref().unwrap().0;
        if unsafe { CreateIoCompletionPort(ends.read.0, port, READ, 0) } != port
            || unsafe { CreateIoCompletionPort(ends.write.0, port, WRITE, 0) } != port
        {
            let error = last_error();
            Self::wake(&mut state);
            return Err(error);
        }
        let mut pinned = Box::pin(Pending {
            ends,
            ticket: None,
            read,
            write,
            deadline: Instant::now() + time_budget.min(Duration::from_secs(30)),
            stop: Cell::new(None),
            _pin: PhantomPinned,
        });
        pinned.read.ack.set(Ack::Queued);
        // All fallible setup precedes attachment; the reactor owns submission.
        // Moving the Box pointer never moves either kernel descriptor or byte.
        let (ticket, owner) = activate();
        unsafe {
            pinned.as_mut().get_unchecked_mut().ticket = Some(ticket);
        }
        state.active += 1;
        state.operations.insert(id, pinned);
        Self::wake(&mut state); // a newly enrolled deadline can preempt the previous head
        Ok((id, owner))
    }

    pub(crate) fn offer(&self, id: usize, byte: u8) -> bool {
        let mut state = self.state.lock().expect("local read gate poisoned");
        Self::offer_locked(&mut state, id, byte)
    }

    fn offer_locked(state: &mut State<T>, id: usize, byte: u8) -> bool {
        if state.recovering {
            return false;
        }
        let Some(request) = state.operations.get(&id) else {
            return false;
        };
        request.stop_if_due(Instant::now(), false);
        if request.stop.get().is_some() || request.write.ack.get() != Ack::NotSubmitted {
            Self::wake(state);
            return false;
        }
        unsafe {
            *request.write.byte.get() = byte;
        }
        request.write.ack.set(Ack::Queued);
        Self::wake(state);
        true
    }

    fn wake(state: &mut State<T>) {
        if state.wake_posted || state.recovering {
            return;
        }
        if let Some(port) = state.port.as_ref() {
            if unsafe { PostQueuedCompletionStatus(port.0, 0, CONTROL, ptr::null_mut()) } != 0 {
                state.wake_posted = true;
            } else {
                // Bounded idle wait ensures the reactor observes failed posting.
                state.recovering = true;
            }
        }
    }

    pub(crate) fn cancellation_changed(&self) {
        Self::wake(&mut self.state.lock().expect("local read gate poisoned"));
    }

    pub(crate) fn wait_idle(&self) {
        let state = self.state.lock().expect("local read gate poisoned");
        let mut state = self.idle.wait_while(state, |state| state.running).unwrap();
        assert_eq!(state.active, 0);
        assert!(state.operations.is_empty());
        if let Some(thread) = state.thread.take() {
            thread.join().unwrap();
        }
    }

    pub(crate) fn test_hold_acknowledged(
        &self,
    ) -> (std::sync::mpsc::Receiver<()>, std::sync::mpsc::Sender<()>) {
        let (arrived, observed) = std::sync::mpsc::channel();
        let (allow, release) = std::sync::mpsc::channel();
        let previous = self
            .state
            .lock()
            .unwrap()
            .test_ack_gate
            .replace((arrived, release));
        assert!(previous.is_none());
        (observed, allow)
    }

    pub(crate) fn receipts(&self) -> ReceiptCounts {
        self.state.lock().unwrap().count
    }

    /// Fault injection reaches the same branch as a failed completion dequeue.
    pub(crate) fn test_offer_then_lose_port(&self, id: usize, byte: u8) -> bool {
        let mut state = self.state.lock().unwrap();
        let offered = Self::offer_locked(&mut state, id, byte);
        if offered {
            state.test_fault_after_submit = Some(id);
        }
        offered
    }

    pub(crate) fn test_abort_kernel_only(&self, id: usize) -> bool {
        let state = self.state.lock().unwrap();
        state.operations.get(&id).is_some_and(|request| {
            request.read.ack.get() == Ack::Pending
                && unsafe { CancelIoEx(request.ends.read.0, request.read.io.get()) } != 0
        })
    }

    pub(crate) fn test_kernel_read_pending(&self, id: usize) -> bool {
        self.state
            .lock()
            .unwrap()
            .operations
            .get(&id)
            .is_some_and(|request| request.read.ack.get() == Ack::Pending)
    }

    fn accept_packet(
        state: &mut State<T>,
        key: usize,
        io: *mut Overlapped,
        status: u32,
        bytes: u32,
    ) {
        let request = state.operations.values().find_map(|request| {
            let op = match key {
                READ => &request.read,
                WRITE => &request.write,
                _ => return None,
            };
            (op.io.get() == io && op.ack.get() == Ack::Pending).then_some((request, op))
        });
        let Some((request, operation)) = request else {
            state.recovering = true; // unknown pointer is never dereferenced or freed
            return;
        };
        operation.ack.set(Ack::Complete(status, bytes));
        if key == READ {
            state.count.read += 1;
        } else {
            state.count.write += 1;
        }
        if (status, bytes) != (0, 1) && request.stop.get().is_none() {
            request
                .stop
                .set(Some(ReadCompletion::Failed(if status == 0 {
                    31
                } else {
                    status
                })));
        }
    }

    fn run(&self, port: usize) {
        let mut packet: Option<(usize, *mut Overlapped, u32, u32)> = None;
        loop {
            let mut state = self.state.lock().expect("local read gate poisoned");
            if let Some((key, io, status, bytes)) = packet.take().filter(|_| !state.recovering) {
                if !io.is_null() {
                    Self::accept_packet(&mut state, key, io, status, bytes);
                } else if key == CONTROL && status == 0 {
                    state.wake_posted = false;
                } else if status != WAIT_TIMEOUT {
                    state.recovering = true;
                }
            }
            let recovering = state.recovering;
            if recovering {
                // No future packet can be consumed. Each separate manual-reset
                // per-operation event is still owned until the kernel acknowledges it.
                drop(state.port.take());
            }
            let now = Instant::now();
            let mut recovered_read = 0;
            let mut recovered_write = 0;
            let mut inject_fault = false;
            for (id, request) in &state.operations {
                request.stop_if_due(now, recovering);
                if recovering {
                    recovered_read += usize::from(request.read.recover(&request.ends.read));
                    recovered_write += usize::from(request.write.recover(&request.ends.write));
                } else if request.stop.get().is_none() {
                    let submitted = request
                        .read
                        .submit(&request.ends.read, true)
                        .and_then(|()| request.write.submit(&request.ends.write, false));
                    if let Err(status) = submitted {
                        request.stop.set(Some(ReadCompletion::Failed(status)));
                        request.stop_if_due(now, false);
                    } else if state.test_fault_after_submit == Some(*id)
                        && request.read.ack.get() == Ack::Pending
                        && request.write.ack.get() == Ack::Pending
                    {
                        inject_fault = true;
                    }
                }
            }
            if inject_fault {
                state.test_fault_after_submit = None;
                state.recovering = true;
                continue;
            }
            state.count.read += recovered_read;
            state.count.write += recovered_write;
            state.count.recovered += recovered_read + recovered_write;
            let terminal = state
                .operations
                .iter()
                .find_map(|(id, request)| request.result().map(|result| (*id, result)));
            if let Some((id, result)) = terminal {
                let mut pending = state.operations.remove(&id).unwrap();
                let ticket = unsafe { pending.as_mut().get_unchecked_mut().ticket.take().unwrap() };
                let pause = state.test_ack_gate.take();
                drop(state);
                // Both handles, events and pinned descriptors retire before any Task outcome.
                drop(pending);
                if let Some((arrived, release)) = pause {
                    if arrived.send(()).is_ok() {
                        let _ = release.recv_timeout(Duration::from_secs(5));
                    }
                }
                ticket.finish(result);
                self.state.lock().unwrap().active -= 1;
                continue;
            }
            if state.operations.is_empty() {
                drop(state.port.take());
                state.running = false;
                state.recovering = false;
                state.wake_posted = false;
                state.test_fault_after_submit = None;
                self.idle.notify_all();
                return;
            }
            let wait = state
                .operations
                .values()
                .filter(|request| request.stop.get().is_none())
                .map(|request| request.deadline.saturating_duration_since(now).as_millis())
                .min()
                .unwrap_or(250)
                .clamp(1, 250) as u32;
            drop(state);
            if recovering {
                // Fault retirement only: scan owned events, no worker or per-op thread.
                thread::sleep(Duration::from_millis(1));
                continue;
            }
            let (mut bytes, mut key, mut io) = (0, 0, ptr::null_mut());
            let ok =
                unsafe { GetQueuedCompletionStatus(port, &mut bytes, &mut key, &mut io, wait) };
            let status = if ok == 0 { last_error() } else { 0 };
            packet = Some((key, io, status, bytes));
        }
    }
}
