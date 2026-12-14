//! Private Windows overlapped pipe read probe. No Wang builtin or raw endpoint.

use std::{
    cell::{Cell, UnsafeCell},
    collections::BTreeMap,
    ffi::{c_char, c_void, CString},
    marker::PhantomPinned,
    pin::Pin,
    ptr,
    sync::{Arc, Condvar, Mutex},
    thread,
};

const INVALID: usize = usize::MAX;
const WAIT_FOREVER: u32 = u32::MAX;
const ERROR_IO_PENDING: u32 = 997;
const ERROR_OPERATION_ABORTED: u32 = 995;
const ERROR_NOT_FOUND: u32 = 1168;
const READ: usize = 1;
const CONTROL: usize = 2;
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
    fn GetCurrentProcess() -> usize;
    fn DuplicateHandle(
        source_proc: usize,
        source: usize,
        target_proc: usize,
        target: *mut usize,
        access: u32,
        inherit: i32,
        options: u32,
    ) -> i32;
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
    fn duplicate(&self) -> Result<Self, u32> {
        let mut copy = 0;
        let ok = unsafe {
            let me = GetCurrentProcess();
            DuplicateHandle(me, self.0, me, &mut copy, 0, 0, 2)
        };
        if ok == 0 {
            Err(last_error())
        } else {
            Self::new(copy)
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

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReadCompletion {
    Byte(u8),
    Aborted,
    Failed(u32),
}

pub(crate) trait ReadTicket: Send + 'static {
    fn cancelled(&self) -> bool;
    fn finish(self, result: ReadCompletion);
}

struct Pending<T> {
    ends: Endpoints,
    ticket: Option<T>,
    io: UnsafeCell<Overlapped>,
    byte: UnsafeCell<u8>,
    cancel_sent: Cell<bool>,
    _pin: PhantomPinned,
}

struct State<T> {
    port: Option<Handle>,
    thread: Option<thread::JoinHandle<()>>,
    reads: BTreeMap<usize, Pin<Box<Pending<T>>>>,
    active: usize, // remains charged through terminal publication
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
                reads: BTreeMap::new(),
                active: 0,
                test_ack_gate: None,
            }),
            idle: Condvar::new(),
        })
    }

    pub(crate) fn start<U>(
        self: &Arc<Self>,
        ends: Endpoints,
        activate: impl FnOnce() -> (T, U),
    ) -> Result<(usize, U), u32> {
        let mut state = self.state.lock().expect("local read gate poisoned");
        if state.active >= CAPACITY {
            return Err(56); // ERROR_TOO_MANY_CMDS
        }
        if state.port.is_none() {
            if let Some(before) = state.thread.take() {
                before.join().unwrap();
            }
            let port = match Handle::new(unsafe { CreateIoCompletionPort(INVALID, 0, 0, 1) }) {
                Ok(port) => port,
                Err(error) => return Err(error),
            };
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
        }
        let port = state.port.as_ref().unwrap().0;
        if unsafe { CreateIoCompletionPort(ends.read.0, port, READ, 0) } != port {
            let error = last_error();
            Self::post(port);
            return Err(error);
        }
        let mut pinned = Box::pin(Pending {
            ends,
            ticket: None,
            io: UnsafeCell::default(),
            byte: UnsafeCell::new(0),
            cancel_sent: Cell::new(false),
            _pin: PhantomPinned,
        });
        let io = pinned.io.get();
        let success = unsafe {
            ReadFile(
                pinned.ends.read.0,
                pinned.byte.get().cast(),
                1,
                ptr::null_mut(),
                io,
            )
        };
        if success == 0 {
            let status = last_error();
            if status != ERROR_IO_PENDING {
                // This path did not transfer a reference to the kernel.
                Self::post(port);
                return Err(status);
            }
        }
        // The queue lock prevents retirement before the accepted kernel
        // read becomes a scoped Task. Refused operations never create a Task.
        // Moving the Box pointer never moves the OVERLAPPED.
        let (ticket, owner) = activate();
        let cancelled = ticket.cancelled();
        unsafe {
            pinned.as_mut().get_unchecked_mut().ticket = Some(ticket);
        }
        state.active += 1;
        assert!(state.reads.insert(io as usize, pinned).is_none());
        if cancelled {
            Self::post(port);
        }
        Ok((io as usize, owner))
    }

    fn post(port: usize) {
        assert_ne!(
            unsafe { PostQueuedCompletionStatus(port, 0, CONTROL, ptr::null_mut()) },
            0
        );
    }

    pub(crate) fn cancellation_changed(&self) {
        let state = self.state.lock().expect("local read gate poisoned");
        if let Some(port) = state.port.as_ref() {
            Self::post(port.0);
        }
    }

    pub(crate) fn wait_idle(&self) {
        let state = self.state.lock().expect("local read gate poisoned");
        let mut state = self
            .idle
            .wait_while(state, |state| state.port.is_some())
            .unwrap();
        assert_eq!(state.active, 0);
        assert!(state.reads.is_empty());
        if let Some(thread) = state.thread.take() {
            thread.join().unwrap();
        }
    }

    /// Test controller observes real packet acknowledgement before allowing
    /// publication into the Task gate.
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

    /// Test controller only: duplicate the authenticated writer and keep its
    /// own request/event until the write acknowledges. No Wang worker runs it.
    pub(crate) fn test_write_byte(&self, key: usize, byte: u8) -> Result<(), u32> {
        let write = self
            .state
            .lock()
            .unwrap()
            .reads
            .get(&key)
            .ok_or(ERROR_NOT_FOUND)?
            .ends
            .write
            .duplicate()?;
        let event = Handle::new(unsafe { CreateEventA(ptr::null_mut(), 1, 0, ptr::null()) })?;
        let mut io = Overlapped {
            event: event.0,
            ..Overlapped::default()
        };
        let ok = unsafe {
            WriteFile(
                write.0,
                (&byte as *const u8).cast(),
                1,
                ptr::null_mut(),
                &mut io,
            )
        };
        if ok == 0 {
            let error = last_error();
            if error != ERROR_IO_PENDING {
                return Err(error);
            }
            let mut written = 0;
            if unsafe { GetOverlappedResult(write.0, &mut io, &mut written, 1) } == 0 {
                return Err(last_error());
            }
            assert_eq!(written, 1);
        }
        Ok(())
    }

    fn run(&self, port: usize) {
        loop {
            let (mut bytes, mut key, mut io) = (0, 0, ptr::null_mut());
            let success = unsafe {
                GetQueuedCompletionStatus(port, &mut bytes, &mut key, &mut io, WAIT_FOREVER)
            };
            let status = if success == 0 { last_error() } else { 0 };
            let mut state = self.state.lock().expect("local read gate poisoned");
            match (key, io.is_null()) {
                (READ, false) => {
                    let mut pending = state
                        .reads
                        .remove(&(io as usize))
                        .expect("owned completion");
                    let result = match (status, bytes) {
                        (0, 1) => ReadCompletion::Byte(unsafe { *pending.byte.get() }),
                        (ERROR_OPERATION_ABORTED, 0) => ReadCompletion::Aborted,
                        (status, _) => ReadCompletion::Failed(status),
                    };
                    let ticket =
                        unsafe { pending.as_mut().get_unchecked_mut().ticket.take().unwrap() };
                    let pause = state.test_ack_gate.take();
                    drop(state);
                    // Exactly one packet acknowledged kernel ownership. No
                    // buffer or endpoint remains live at terminal delivery.
                    drop(pending);
                    if let Some((arrived, release)) = pause {
                        arrived.send(()).unwrap();
                        release
                            .recv_timeout(std::time::Duration::from_secs(5))
                            .unwrap();
                    }
                    ticket.finish(result);
                    state = self.state.lock().expect("local read gate poisoned");
                    state.active -= 1;
                }
                (CONTROL, true) if success != 0 => {
                    for pending in state.reads.values() {
                        if pending.ticket.as_ref().unwrap().cancelled()
                            && !pending.cancel_sent.replace(true)
                        {
                            if unsafe { CancelIoEx(pending.ends.read.0, pending.io.get()) } == 0 {
                                // NOT_FOUND is a ready-vs-cancel race, not permission to free.
                                assert_eq!(last_error(), ERROR_NOT_FOUND);
                            }
                        }
                    }
                }
                _ => panic!("unexpected private IOCP completion: status={status}, key={key}"),
            }
            if state.reads.is_empty() {
                drop(state.port.take());
                self.idle.notify_all();
                return;
            }
        }
    }
}
