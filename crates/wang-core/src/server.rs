//! Threaded TCP server for the `server.*` builtins.
//!
//! Concurrency model: one acceptor OS thread + one worker OS thread per live
//! connection. Readiness multiplexing (epoll / IOCP / kqueue) is **[planned]**;
//! the current thread-per-connection model scales thread count with the
//! connection count, so very large connection fan-out is the known boundary.
//!
//! Wire protocol (binary, length-prefixed, no JSON):
//!
//! ```text
//! frame  = u32 LE payload_len | payload
//! rpc payload = u8 method_len | method UTF-8 | params bytes
//! ```
//!
//! Built-in methods:
//! - `echo`  : reply payload is the request payload unchanged.
//! - `add`   : params = two i64 LE (16 bytes); reply = one i64 LE sum (8 bytes).

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct ServerInner {
    listener: Option<TcpListener>,
    addr: String,
    conns: HashMap<usize, Arc<std::net::TcpStream>>,
    stopping: bool,
    active: Arc<AtomicUsize>,
    failed: Arc<AtomicUsize>,
    mode: String,
}

impl ServerInner {
    fn new(listener: TcpListener) -> Self {
        let addr = listener
            .local_addr()
            .map(|a| a.to_string())
            .unwrap_or_else(|_| "unknown".to_string());
        Self {
            listener: Some(listener),
            addr,
            conns: HashMap::new(),
            stopping: false,
            active: Arc::new(AtomicUsize::new(0)),
            failed: Arc::new(AtomicUsize::new(0)),
            mode: "echo".to_string(),
        }
    }
}

pub struct ServerRegistry {
    servers: HashMap<i64, Arc<Mutex<ServerInner>>>,
    next: i64,
}

impl Default for ServerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ServerRegistry {
    pub fn new() -> Self {
        Self {
            servers: HashMap::new(),
            next: 1,
        }
    }

    pub fn bind(&mut self, addr: &str) -> Result<i64, String> {
        let listener = TcpListener::bind(addr).map_err(|e| format!("bind {}: {}", addr, e))?;
        let id = self.next;
        self.next += 1;
        self.servers
            .insert(id, Arc::new(Mutex::new(ServerInner::new(listener))));
        Ok(id)
    }

    pub fn start(&mut self, id: i64, mode: &str) -> Result<(), String> {
        let inner = self
            .servers
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("unknown server handle {}", id))?;
        let listener = {
            let mut g = inner.lock().unwrap();
            g.mode = mode.to_string();
            g.listener.take()
        };
        let listener = listener.ok_or_else(|| format!("server {} already started", id))?;
        let active = inner.lock().unwrap().active.clone();

        thread::spawn(move || {
            let mut next = 0usize;
            loop {
                if inner.lock().unwrap().stopping {
                    break;
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nodelay(true);
                        let conn = Arc::new(stream);
                        {
                            let mut g = inner.lock().unwrap();
                            g.conns.insert(next, conn.clone());
                            next += 1;
                        }
                        let active = active.clone();
                        let failed = inner.lock().unwrap().failed.clone();
                        let inner2 = inner.clone();
                    let builder = thread::Builder::new();
                    let spawned = builder.spawn(move || {
                        active.fetch_add(1, Ordering::SeqCst);
                        serve_conn(&conn, &inner2);
                        active.fetch_sub(1, Ordering::SeqCst);
                    });
                    if spawned.is_err() {
                        // Thread spawn denied (commit / thread limit); record the
                        // failure instead of panicking and crashing the whole
                        // server, and drop the socket so the peer sees EOF.
                        failed.fetch_add(1, Ordering::SeqCst);
                        let mut g = inner.lock().unwrap();
                        g.conns.remove(&(next - 1));
                    }
                    }
                    Err(_) => {
                        if inner.lock().unwrap().stopping {
                            break;
                        }
                        thread::sleep(Duration::from_millis(1));
                    }
                }
            }
        });
        Ok(())
    }

    /// Stop accepting, drain in-flight connections up to `drain_ms`, then
    /// force-close the rest. Returns elapsed wall time in microseconds.
    pub fn shutdown(&mut self, id: i64, drain_ms: i64) -> Result<i64, String> {
        let inner = self
            .servers
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("unknown server handle {}", id))?;
        {
            let mut g = inner.lock().unwrap();
            g.stopping = true;
            g.listener.take();
        }
        let start = Instant::now();
        let deadline = start + Duration::from_millis(drain_ms.max(0) as u64);
        while inner.lock().unwrap().active.load(Ordering::SeqCst) > 0
            && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(1));
        }
        {
            let mut g = inner.lock().unwrap();
            g.conns.clear();
        }
        Ok(start.elapsed().as_micros() as i64)
    }

    pub fn count(&self, id: i64) -> Result<i64, String> {
        let inner = self
            .servers
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("unknown server handle {}", id))?;
        let n = inner.lock().unwrap().active.load(Ordering::SeqCst) as i64;
        Ok(n)
    }

    pub fn addr(&self, id: i64) -> Result<String, String> {
        let inner = self
            .servers
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("unknown server handle {}", id))?;
        let a = inner.lock().unwrap().addr.clone();
        Ok(a)
    }

    pub fn failures(&self, id: i64) -> Result<i64, String> {
        let inner = self
            .servers
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("unknown server handle {}", id))?;
        let n = inner.lock().unwrap().failed.load(Ordering::SeqCst) as i64;
        Ok(n)
    }
}

/// Length-prefixed frame: `u32 LE payload_len | payload`. Used by the Wang
/// RPC client; no intermediate string is produced.
pub fn frame_encode(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Read a `u32 LE` frame length from the first 4 bytes. Returns -1 on a short
/// header.
pub fn frame_len(buf: &[u8]) -> i64 {
    if buf.len() < 4 {
        return -1;
    }
    u32::from_le_bytes(buf[0..4].try_into().unwrap()) as i64
}

/// Pack two i64 as 16 bytes of little-endian pair (RPC params for `add`).
pub fn pack_i64_pair(a: i64, b: i64) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    out.extend_from_slice(&a.to_le_bytes());
    out.extend_from_slice(&b.to_le_bytes());
    out
}

/// Read the first i64 little-endian from a reply buffer; 0 on a short buffer.
pub fn unpack_i64(buf: &[u8]) -> i64 {
    if buf.len() < 8 {
        return 0;
    }
    i64::from_le_bytes(buf[0..8].try_into().unwrap())
}

fn read_exact(stream: &std::net::TcpStream, buf: &mut [u8]) -> Result<(), String> {
    let mut s = stream.try_clone().map_err(|e| e.to_string())?;
    let mut read = 0;
    while read < buf.len() {
        match s.read(&mut buf[read..]) {
            Ok(0) => return Err("connection closed".to_string()),
            Ok(n) => read += n,
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

fn write_frame(stream: &std::net::TcpStream, payload: &[u8]) -> Result<(), String> {
    let mut s = stream.try_clone().map_err(|e| e.to_string())?;
    let header = (payload.len() as u32).to_le_bytes();
    s.write_all(&header).map_err(|e| e.to_string())?;
    s.write_all(payload).map_err(|e| e.to_string())?;
    s.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn dispatch(mode: &str, payload: &[u8]) -> Vec<u8> {
    match mode {
        "add" => {
            if payload.len() < 16 {
                return Vec::new();
            }
            let a = i64::from_le_bytes(payload[0..8].try_into().unwrap());
            let b = i64::from_le_bytes(payload[8..16].try_into().unwrap());
            (a + b).to_le_bytes().to_vec()
        }
        _ => payload.to_vec(),
    }
}

fn serve_conn(conn: &Arc<std::net::TcpStream>, inner: &Arc<Mutex<ServerInner>>) {
    let mode = inner.lock().unwrap().mode.clone();
    let mut len_buf = [0u8; 4];
    loop {
        if read_exact(conn, &mut len_buf).is_err() {
            break;
        }
        let n = u32::from_le_bytes(len_buf) as usize;
        if n == 0 {
            break;
        }
        let mut payload = vec![0u8; n];
        if read_exact(conn, &mut payload).is_err() {
            break;
        }
        let reply = dispatch(&mode, &payload);
        if write_frame(conn, &reply).is_err() {
            break;
        }
    }
}

impl Drop for ServerRegistry {
    fn drop(&mut self) {
        for inner in self.servers.values() {
            if let Ok(mut g) = inner.lock() {
                g.stopping = true;
                g.conns.clear();
            }
        }
    }
}
