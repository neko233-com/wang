use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

pub enum NetHandle {
    TcpListener(TcpListener),
    TcpStream(TcpStream),
    Udp(UdpSocket),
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
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => {
                stream
                    .write_all(data.as_bytes())
                    .map_err(|e| format!("send on handle {}: {}", id, e))?;
                stream.flush().map_err(|e| e.to_string())?;
                Ok(data.len() as i32)
            }
            Some(_) => Err(format!("handle {} is not a TCP stream", id)),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn tcp_recv(&mut self, id: i64, max: i32) -> Result<String, String> {
        match self.handles.get_mut(&id) {
            Some(NetHandle::TcpStream(stream)) => {
                let mut buf = vec![0u8; max.clamp(1, 16 * 1024 * 1024) as usize];
                let n = stream
                    .read(&mut buf)
                    .map_err(|e| format!("recv on handle {}: {}", id, e))?;
                Ok(String::from_utf8_lossy(&buf[..n]).to_string())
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
        match self.handles.get(&id) {
            Some(NetHandle::Udp(socket)) => {
                socket
                    .send_to(data.as_bytes(), addr)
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
                let (n, _addr) = socket
                    .recv_from(&mut buf)
                    .map_err(|e| format!("udp recv on handle {}: {}", id, e))?;
                Ok(String::from_utf8_lossy(&buf[..n]).to_string())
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
            Some(NetHandle::TcpListener(_)) | Some(NetHandle::Ws(_)) => Ok(String::new()),
            None => Err(format!("unknown network handle {}", id)),
        }
    }

    pub fn ws_connect(&mut self, url: &str) -> Result<i64, String> {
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
