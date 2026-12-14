use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

// Winsock copies the available prefix, discards the datagram tail and
// returns WSAEMSGSIZE. Unix instead returns the number of bytes copied.
fn recv_datagram(socket: &UdpSocket, dst: &mut [u8]) -> std::io::Result<usize> {
    match socket.recv_from(dst) {
        Ok((n, _)) => Ok(n),
        #[cfg(windows)]
        Err(e) if e.raw_os_error() == Some(10040) => Ok(dst.len()),
        Err(e) => Err(e),
    }
}

pub enum NetHandle {
    TcpListener(TcpListener),
    TcpStream(TcpStream),
    Udp(UdpSocket),
    WsListener(TcpListener),
    Ws(Box<WebSocket<MaybeTlsStream<TcpStream>>>),
}

#[derive(Default)]
pub struct NetRegistry {
    next: i64,
    handles: HashMap<i64, NetHandle>,
}

impl NetRegistry {
    pub fn new() -> Self {
        Self {
            next: 1,
            handles: HashMap::new(),
        }
    }

    fn insert(&mut self, handle: NetHandle) -> i64 {
        let id = self.next;
        self.next += 1;
        self.handles.insert(id, handle);
        id
    }

    pub fn close(&mut self, id: i64) -> Result<(), String> {
        self.handles
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| format!("unknown network handle {}", id))
    }

    pub fn tcp_listen(&mut self, addr: &str) -> Result<i64, String> {
        let listener = TcpListener::bind(addr).map_err(|e| format!("bind {}: {}", addr, e))?;
        Ok(self.insert(NetHandle::TcpListener(listener)))
    }

    pub fn tcp_accept(&mut self, id: i64) -> Result<i64, String> {
        match self.handles.get(&id) {
            Some(NetHandle::TcpListener(listener)) => {
                let (stream, _) = listener
                    .accept()
                    .map_err(|e| format!("accept on handle {}: {}", id, e))?;
                Ok(self.insert(NetHandle::TcpStream(stream)))
            }
            Some(_) => Err(format!("handle {} is not a TCP listener", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn tcp_connect(&mut self, addr: &str) -> Result<i64, String> {
        let stream = TcpStream::connect(addr).map_err(|e| format!("connect {}: {}", addr, e))?;
        let _ = stream.set_nodelay(true);
        Ok(self.insert(NetHandle::TcpStream(stream)))
    }

    pub fn tcp_send(&mut self, id: i64, data: &str) -> Result<i32, String> {
        self.tcp_send_bytes(id, data.as_bytes())
    }

    /// Byte-exact send. Protocol clients (Postgres, MySQL, Kafka) frame their
    /// own bytes and cannot go through `&str`.
    pub fn tcp_send_bytes(&mut self, id: i64, data: &[u8]) -> Result<i32, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => {
                stream
                    .write_all(data)
                    .map_err(|e| format!("send on handle {}: {}", id, e))?;
                stream.flush().map_err(|e| e.to_string())?;
                Ok(data.len() as i32)
            }
            Some(_) => Err(format!("handle {} is not a TCP stream", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn tcp_recv(&mut self, id: i64, max: i32) -> Result<String, String> {
        let bytes = self.tcp_recv_bytes(id, max)?;
        Ok(String::from_utf8_lossy(&bytes).to_string())
    }

    /// Read directly into a caller-supplied buffer slice. No intermediate
    /// `Vec<u8>` or string is allocated. Returns the number of bytes read;
    /// 0 means the peer closed the connection cleanly.
    pub fn tcp_recv_into(&mut self, id: i64, dst: &mut [u8]) -> Result<i32, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => {
                let n = stream
                    .read(dst)
                    .map_err(|e| format!("recv on handle {}: {}", id, e))?;
                Ok(n as i32)
            }
            Some(_) => Err(format!("handle {} is not a TCP stream", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    /// Byte-exact receive. Unlike `tcp_recv`, invalid UTF-8 is preserved.
    pub fn tcp_recv_bytes(&mut self, id: i64, max: i32) -> Result<Vec<u8>, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => {
                let mut buf = vec![0u8; max.clamp(1, 16 * 1024 * 1024) as usize];
                let n = stream
                    .read(&mut buf)
                    .map_err(|e| format!("recv on handle {}: {}", id, e))?;
                buf.truncate(n);
                Ok(buf)
            }
            Some(_) => Err(format!("handle {} is not a TCP stream", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn udp_bind(&mut self, addr: &str) -> Result<i64, String> {
        let socket = UdpSocket::bind(addr).map_err(|e| format!("bind udp {}: {}", addr, e))?;
        Ok(self.insert(NetHandle::Udp(socket)))
    }

    pub fn udp_send(&mut self, id: i64, addr: &str, data: &str) -> Result<i32, String> {
        self.udp_send_slice(id, addr, data.as_bytes())
    }

    /// Byte-exact UDP send from a caller-supplied slice; no copy.
    pub fn udp_send_slice(&mut self, id: i64, addr: &str, data: &[u8]) -> Result<i32, String> {
        match self.handles.get(&id) {
            Some(NetHandle::Udp(socket)) => {
                socket
                    .send_to(data, addr)
                    .map_err(|e| format!("udp send to {}: {}", addr, e))?;
                Ok(data.len() as i32)
            }
            Some(_) => Err(format!("handle {} is not a UDP socket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn udp_recv(&mut self, id: i64, max: i32) -> Result<String, String> {
        match self.handles.get(&id) {
            Some(NetHandle::Udp(socket)) => {
                let mut buf = vec![0u8; max.clamp(1, 65535) as usize];
                let n = recv_datagram(socket, &mut buf)
                    .map_err(|e| format!("udp recv on handle {}: {}", id, e))?;
                Ok(String::from_utf8_lossy(&buf[..n]).to_string())
            }
            Some(_) => Err(format!("handle {} is not a UDP socket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    /// Receive a datagram directly into a caller-supplied slice; no intermediate
    /// `Vec<u8>`. Returns the number of bytes received.
    pub fn udp_recv_into(&mut self, id: i64, dst: &mut [u8]) -> Result<i32, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::Udp(socket)) => {
                let n = recv_datagram(socket, dst)
                    .map_err(|e| format!("udp recv on handle {}: {}", id, e))?;
                Ok(n as i32)
            }
            Some(_) => Err(format!("handle {} is not a UDP socket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn set_timeout(&mut self, id: i64, ms: i32) -> Result<(), String> {
        let duration = Some(Duration::from_millis(ms.max(0) as u64));
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => stream
                .set_read_timeout(if ms <= 0 { None } else { duration })
                .map_err(|e| e.to_string())?,
            Some(NetHandle::Udp(socket)) => socket
                .set_read_timeout(if ms <= 0 { None } else { duration })
                .map_err(|e| e.to_string())?,
            Some(_) => return Err(format!("handle {} does not support timeouts", id)),
            None => return Err(format!("unknown network handle {}", id)),
        }
        Ok(())
    }

    pub fn local_addr(&self, id: i64) -> Result<String, String> {
        match self.handles.get(&id) {
            Some(NetHandle::TcpListener(l)) => l.local_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::WsListener(l)) => l.local_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::TcpStream(s)) => s.local_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::Udp(u)) => u.local_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::Ws(_)) => Ok(String::new()),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn peer_addr(&self, id: i64) -> Result<String, String> {
        match self.handles.get(&id) {
            Some(NetHandle::TcpStream(s)) => s.peer_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::Udp(u)) => u.peer_addr().map(|a| a.to_string()).map_err(|e| e.to_string()),
            Some(NetHandle::TcpListener(_)) | Some(NetHandle::WsListener(_)) | Some(NetHandle::Ws(_)) => Ok(String::new()),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn ws_listen(&mut self, addr: &str) -> Result<i64, String> {
        let listener = TcpListener::bind(addr).map_err(|e| format!("bind ws {}: {}", addr, e))?;
        Ok(self.insert(NetHandle::WsListener(listener)))
    }

    pub fn ws_accept(&mut self, id: i64) -> Result<i64, String> {
        match self.handles.get(&id) {
            Some(NetHandle::WsListener(listener)) => {
                let (stream, _) = listener
                    .accept()
                    .map_err(|e| format!("ws accept on handle {}: {}", id, e))?;
                let _ = stream.set_nodelay(true);
                let socket = tungstenite::accept(MaybeTlsStream::Plain(stream))
                    .map_err(|e| format!("websocket accept on handle {}: {}", id, e))?;
                Ok(self.insert(NetHandle::Ws(Box::new(socket))))
            }
            Some(_) => Err(format!("handle {} is not a WebSocket listener", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn ws_connect(&mut self, url: &str) -> Result<i64, String> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let (socket, _response) =
            tungstenite::connect(url).map_err(|e| format!("websocket connect {}: {}", url, e))?;
        Ok(self.insert(NetHandle::Ws(Box::new(socket))))
    }

    pub fn ws_send(&mut self, id: i64, data: &str) -> Result<(), String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::Ws(socket)) => socket
                .send(Message::Text(data.to_string()))
                .map_err(|e| format!("websocket send: {}", e)),
            Some(_) => Err(format!("handle {} is not a websocket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn ws_recv(&mut self, id: i64) -> Result<String, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::Ws(socket)) => loop {
                match socket.read() {
                    Ok(Message::Text(text)) => return Ok(text),
                    Ok(Message::Binary(data)) => {
                        return Ok(String::from_utf8_lossy(&data).to_string())
                    }
                    Ok(Message::Close(_)) => return Ok(String::new()),
                    Ok(Message::Ping(data)) => {
                        let _ = socket.send(Message::Pong(data));
                    }
                    Ok(_) => continue,
                    Err(e) => return Err(format!("websocket recv: {}", e)),
                }
            },
            Some(_) => Err(format!("handle {} is not a websocket", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }
}

impl Drop for NetRegistry {
    fn drop(&mut self) {
        self.handles.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn websocket_client_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut socket = tungstenite::accept(stream).unwrap();
            let message = socket.read().unwrap();
            socket.send(message).unwrap();
        });

        let mut registry = NetRegistry::new();
        let handle = registry.ws_connect(&format!("ws://{}", addr)).unwrap();
        registry.ws_send(handle, "ping").unwrap();
        assert_eq!(registry.ws_recv(handle).unwrap(), "ping");
        registry.close(handle).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn websocket_server_roundtrip() {
        let mut registry = NetRegistry::new();
        let listener = registry.ws_listen("127.0.0.1:0").unwrap();
        let addr = registry.local_addr(listener).unwrap();
        let client = thread::spawn(move || {
            let (mut socket, _) = tungstenite::connect(format!("ws://{}", addr)).unwrap();
            socket.send(Message::Text("hello".to_string())).unwrap();
            let reply = socket.read().unwrap();
            assert_eq!(reply, Message::Text("hello".to_string()));
        });

        let handle = registry.ws_accept(listener).unwrap();
        assert_eq!(registry.ws_recv(handle).unwrap(), "hello");
        registry.ws_send(handle, "hello").unwrap();
        registry.close(handle).unwrap();
        registry.close(listener).unwrap();
        client.join().unwrap();
    }

    #[test]
    fn tcp_byte_into_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 5];
            let n = stream.read(&mut buf).unwrap();
            let _ = stream.write_all(&buf[..n]);
        });

        let mut registry = NetRegistry::new();
        let handle = registry.tcp_connect(&format!("{}", addr)).unwrap();
        let n = registry.tcp_send_bytes(handle, b"hello").unwrap();
        assert_eq!(n, 5);

        let mut dst = [0u8; 16];
        let m = registry.tcp_recv_into(handle, &mut dst).unwrap();
        assert_eq!(m, 5);
        assert_eq!(&dst[..5], b"hello");
        registry.close(handle).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn tcp_recv_into_partial_window() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4];
            let n = stream.read(&mut buf).unwrap();
            let _ = stream.write_all(&buf[..n]);
        });

        let mut registry = NetRegistry::new();
        let handle = registry.tcp_connect(&format!("{}", addr)).unwrap();
        registry.tcp_send_bytes(handle, b"abcd").unwrap();

        let mut dst = [0u8; 8];
        let n = registry.tcp_recv_into(handle, &mut dst[2..4]).unwrap();
        assert_eq!(n, 2);
        assert_eq!(&dst[2..4], b"ab");
        assert_eq!(dst[0], 0);
        assert_eq!(dst[4], 0);
        registry.close(handle).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn udp_truncation_preserves_prefix_and_message_boundary() {
        let mut registry = NetRegistry::new();
        let h = registry.udp_bind("127.0.0.1:0").unwrap();
        registry.set_timeout(h, 2000).unwrap();
        let addr = registry.local_addr(h).unwrap();
        let tx = UdpSocket::bind("127.0.0.1:0").unwrap();
        for msg in [b"abcdef".as_slice(), b"xyz", b"done"] {
            tx.send_to(msg, &addr).unwrap();
        }
        let mut window = [9; 4];
        assert_eq!(registry.udp_recv_into(h, &mut window[1..3]).unwrap(), 2);
        assert_eq!(window, [9, b'a', b'b', 9]);
        assert_eq!(registry.udp_recv(h, 1).unwrap(), "x");
        assert_eq!(registry.udp_recv(h, 10).unwrap(), "done");
    }

    #[test]
    fn udp_byte_into_roundtrip() {
        let mut registry = NetRegistry::new();
        let server = registry.udp_bind("127.0.0.1:0").unwrap();
        let addr = registry.local_addr(server).unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client.send_to(b"ping", addr).unwrap();

        let mut dst = [0u8; 16];
        let m = registry.udp_recv_into(server, &mut dst).unwrap();
        assert_eq!(m, 4);
        assert_eq!(&dst[..4], b"ping");
        registry.close(server).unwrap();
    }
}
