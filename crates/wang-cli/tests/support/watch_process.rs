//! Shared by watch_source and watch_archive on Win64 only. This is not a
//! general Command translator: only the fixed, space-free test arguments,
//! private cwd and the watch fixture's explicit Wang settings are accepted.
#[path = "../../src/native_test/windows_job.rs"]
mod windows_job;

use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Output},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};
use windows_job::{Image, WatchPoll};

const BUDGET: Duration = Duration::from_secs(45);
const START: Duration = Duration::from_secs(8);
const STOP: Duration = Duration::from_secs(4); // covers T01's 2 s reap
const CLI: &str = env!("CARGO_BIN_EXE_wang");

struct Invocation {
    dir: PathBuf,
    tail: String,
    block: Vec<u16>,
}

impl Invocation {
    fn new(command: &Command) -> Self {
        assert_eq!(command.get_program(), OsStr::new(CLI));
        let dir = command.get_current_dir().unwrap().to_owned();
        let tail = command.get_args().map(|arg| {
            let text = arg.to_str().unwrap();
            assert!(!text.is_empty() && text.bytes().all(|b|
                b.is_ascii_alphanumeric() || b"-_./".contains(&b)));
            text
        }).collect::<Vec<_>>().join(" ");

        let mut vars: BTreeMap<&str, OsString> = BTreeMap::new();
        for k in ["SYSTEMROOT", "WINDIR", "PATH", "USERPROFILE", "LOCALAPPDATA"] {
            if let Some(v) = env::var_os(k) {
                vars.insert(k, v);
            }
        }
        vars.insert("TEMP", dir.as_os_str().to_owned());
        vars.insert("TMP", dir.as_os_str().to_owned());
        for (key, value) in command.get_envs() {
            let k = key.to_str().unwrap();
            assert!(matches!(k, "WANG_HOME" | "WANG_WATCH_STATS" | "WANG_WATCH_BODY_REUSE"));
            if let Some(v) = value {
                vars.insert(k, v.to_owned());
            }
        }
        assert_eq!(vars["WANG_HOME"].as_os_str(), dir.join("wang-home").as_os_str());
        let mut block = Vec::new();
        for (k, v) in vars {
            block.extend(k.encode_utf16());
            block.push(b'=' as u16);
            block.extend(v.encode_wide());
            block.push(0);
        }
        block.push(0);
        Self { dir, tail, block }
    }

    fn capture<'a>(&'a self, watch: &'a mut WatchPoll<'a>, cap: Option<usize>) -> io::Result<Output> {
        let mut image = Image::new(Path::new(CLI));
        image.tail = &self.tail;
        image.cwd = Some(&self.dir);
        image.environment = Some(&self.block);
        image.watch = Some(watch);
        let result = match cap {
            Some(bytes) => image.capture_native_test_with_limits(BUDGET, bytes)?,
            None => image.capture(Some(BUDGET))?,
        };
        if !result.issues.is_empty() {
            return Err(io::Error::other(format!("{}: {:?}: {}", self.tail, result.issues,
                String::from_utf8_lossy(&result.stderr))));
        }
        let status = result.status.ok_or_else(|| io::Error::other("missing exit status"))?;
        Ok(Output { status, stdout: result.stdout, stderr: result.stderr })
    }
}

pub fn output(command: &Command) -> Output {
    Invocation::new(command).capture(&mut |_, _, _, _| Ok(false), None).unwrap()
}

// The supervisor drains both pipes, not two unjoined blocking readers.
// A split UTF-8 scalar stays in the capture until its line is complete.
fn forward(bytes: &[u8], cursor: &mut usize, lines: &Sender<String>, end: bool) -> io::Result<()> {
    let tail = &bytes[*cursor..];
    let count = if end { tail.len() } else {
        tail.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1)
    };
    let text = std::str::from_utf8(&tail[..count]).map_err(io::Error::other)?;
    for line in text.lines() {
        // A dropped reader is not a reason to abandon Job cleanup.
        let _ = lines.send(line.to_owned());
    }
    *cursor += count;
    Ok(())
}

pub struct Child {
    pid: u32,
    stop: Sender<()>,
    done: Option<Receiver<io::Result<(ExitStatus, bool)>>>,
}

impl Child {
    pub fn id(&self) -> u32 {
        self.pid
    }

    fn collect(&mut self, limit: Duration) -> io::Result<(ExitStatus, bool)> {
        let result = self.done.as_ref().unwrap().recv_timeout(limit)
            .map_err(|e| io::Error::other(format!("watch pid={} cleanup unconfirmed: {e}", self.pid)))?;
        self.done = None;
        result
    }

    #[allow(dead_code)] // archive watch expects natural return; source watches normally stop
    pub fn finish(&mut self) {
        let (status, stopped) = self.collect(START).unwrap();
        assert!(!stopped && status.success(), "watcher did not exit on its own: {status}");
    }

    pub fn stop(&mut self) -> io::Result<bool> {
        let _ = self.stop.send(());
        let (status, stopped) = self.collect(STOP)?;
        match (stopped, status.code()) {
            (_, Some(0)) => Ok(false), // natural exit, even if stop raced it
            (true, Some(1)) => Ok(true), // private Job termination code
            _ => Err(io::Error::other(format!("unexpected watch exit: {status}"))),
        }
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        if self.done.is_some() {
            if let Err(error) = self.stop() {
                if !thread::panicking() {
                    panic!("{error}");
                }
                let _ = writeln!(io::stderr(), "watch cleanup also failed: {error}");
            }
        }
    }
}

pub fn spawn(command: &Command) -> (Child, Receiver<String>, Receiver<String>) {
    spawn_inner(command, None)
}

// Limit each cumulative pipe (and thus the total bytes/lines the
// supervisor can forward) for this explicit live fixture. Existing watch
// tests and the one-shot output helper keep their capture behavior.
#[allow(dead_code)] // only the source interface-list target opts in
pub fn spawn_capped(command: &Command) -> (Child, Receiver<String>, Receiver<String>) {
    spawn_inner(command, Some(8 * 1024))
}

fn spawn_inner(command: &Command, cap: Option<usize>) -> (Child, Receiver<String>, Receiver<String>) {
    let invocation = Invocation::new(command);
    let (pid, ready) = mpsc::channel();
    let (stop, cancel) = mpsc::channel();
    let (complete, done) = mpsc::channel();
    let (out, stdout) = mpsc::channel();
    let (err, stderr) = mpsc::channel();
    let mut child = Child { pid: 0, stop, done: Some(done) };

    // Create the supervisor first. No CLI exists if thread creation fails;
    // even a panic during the readiness handshake is covered by Child::drop.
    thread::spawn(move || {
        let supervise = || -> io::Result<(ExitStatus, bool)> {
            let mut first = Some(pid);
            let (mut o, mut e) = (0, 0);
            let mut stopped = false;
            let result = invocation.capture(&mut |id, exited, stdout, stderr| {
                if let Some(sender) = first.take() {
                    let _ = sender.send(id);
                }
                forward(stdout, &mut o, &out, false)?;
                forward(stderr, &mut e, &err, false)?;
                stopped = !exited && !matches!(cancel.try_recv(), Err(mpsc::TryRecvError::Empty));
                Ok(stopped)
            }, cap)?;
            // On cancellation publish complete lines only; a final partial
            // write is not necessarily valid UTF-8.
            forward(&result.stdout, &mut o, &out, !stopped)?;
            forward(&result.stderr, &mut e, &err, !stopped)?;
            Ok((result.status, stopped))
        };
        let receipt = supervise();
        drop((out, err));
        // capture() has returned: no Job, process or pipe handle can escape
        // via the receipt. Never join an unbounded thread from Drop.
        let _ = complete.send(receipt);
    });
    child.pid = ready.recv_timeout(START).expect("watcher did not resume");
    (child, stdout, stderr)
}
