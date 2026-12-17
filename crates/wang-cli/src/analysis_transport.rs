//! Transport limits for the CLI's line-oriented diagnostic endpoint.

use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub(super) const IO_TIMEOUT: Duration = Duration::from_millis(500);
pub(super) const READ_FRAGMENT_BYTES: usize = 1024;
const WRITE_FRAGMENT_BYTES: usize = 16 * 1024;
// Includes the line terminator (if present). Commands need no payload.
const MAX_REQUEST_BYTES: usize = 4096;

/// Read one request, retaining a partial line across a read timeout. A false
/// result means no request is available because the stream ended or quit won.
pub(super) fn read_request(
    reader: &mut impl BufRead,
    quit: &AtomicBool,
    request: &mut Vec<u8>,
) -> io::Result<bool> {
    request.clear();
    loop {
        if quit.load(Ordering::Acquire) {
            return Ok(false);
        }
        let bytes = match reader.fill_buf() {
            Ok(bytes) => bytes,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error),
        };
        if quit.load(Ordering::Acquire) {
            return Ok(false);
        }
        if bytes.is_empty() {
            return Ok(!request.is_empty());
        }
        let newline = bytes.iter().position(|&byte| byte == b'\n');
        let take = newline.map_or(bytes.len(), |index| index + 1);
        if take > MAX_REQUEST_BYTES - request.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "analysis request exceeds 4096 wire bytes",
            ));
        }
        request.extend_from_slice(&bytes[..take]);
        reader.consume(take);
        if newline.is_some() {
            return Ok(true);
        }
    }
}

/// A socket write may make partial progress. Recheck quit before every
/// write rather than passing an arbitrarily long reply to write_all.
pub(super) fn write_response(
    writer: &mut impl Write,
    quit: &AtomicBool,
    mut response: &[u8],
) -> io::Result<bool> {
    while !response.is_empty() {
        if quit.load(Ordering::Acquire) {
            return Ok(false);
        }
        let chunk = &response[..response.len().min(WRITE_FRAGMENT_BYTES)];
        match writer.write(chunk) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(count) => response = &response[count..],
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Cursor, Read};

    #[test]
    fn analysis_requests_keep_crlf_and_eof_compatibility_across_fragments() {
        let source = b"{\"cmd\":\"status\"}\r\n{\"cmd\":\"quit\"}";
        let mut reader = BufReader::with_capacity(3, Cursor::new(source));
        let mut request = Vec::new();
        let quit = AtomicBool::new(false);
        assert!(read_request(&mut reader, &quit, &mut request).unwrap());
        assert_eq!(request.as_slice(), b"{\"cmd\":\"status\"}\r\n");
        assert!(read_request(&mut reader, &quit, &mut request).unwrap());
        assert_eq!(request.as_slice(), b"{\"cmd\":\"quit\"}");
        assert!(!read_request(&mut reader, &quit, &mut request).unwrap());
        let mut reply = Vec::new();
        assert!(write_response(&mut reply, &quit, b"{\"event\":\"status\"}\n").unwrap());
        assert_eq!(reply.as_slice(), b"{\"event\":\"status\"}\n");
    }

    #[test]
    fn analysis_request_ceiling_counts_wire_bytes_including_newline() {
        let quit = AtomicBool::new(false);
        let mut request = Vec::new();
        let normal = b"{\"cmd\":\"status\"}\n";
        for excess in [0, 1] {
            let mut input = vec![b' '; MAX_REQUEST_BYTES - normal.len() + excess];
            input.extend_from_slice(normal);
            let mut reader = BufReader::with_capacity(READ_FRAGMENT_BYTES, Cursor::new(input));
            let result = read_request(&mut reader, &quit, &mut request);
            if excess == 0 {
                assert!(result.unwrap());
                assert_eq!(request.len(), MAX_REQUEST_BYTES);
                assert!(request.ends_with(normal));
            } else {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
                assert!(request.len() <= MAX_REQUEST_BYTES);
            }
        }
    }

    struct FragmentReader<'a> {
        quit: &'a AtomicBool,
        calls: usize,
    }

    impl Read for FragmentReader<'_> {
        fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
            self.calls += 1;
            let bytes: &[u8] = match self.calls {
                1 => b"{\"cmd",
                2 => return Err(io::ErrorKind::TimedOut.into()),
                3 => b"\":\"status",
                4 => {
                    self.quit.store(true, Ordering::Release);
                    b"\"}\n"
                }
                _ => panic!("read after quit"),
            };
            dst[..bytes.len()].copy_from_slice(bytes);
            Ok(bytes.len())
        }
    }

    struct FragmentWriter<'a> {
        quit: &'a AtomicBool,
        written: Vec<u8>,
    }

    impl Write for FragmentWriter<'_> {
        fn write(&mut self, src: &[u8]) -> io::Result<usize> {
            assert!(self.written.is_empty(), "write after quit");
            let count = src.len().min(3);
            self.written.extend_from_slice(&src[..count]);
            self.quit.store(true, Ordering::Release);
            Ok(count)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn analysis_quit_wins_before_dispatch_and_stops_remaining_reply() {
        let quit = AtomicBool::new(false);
        let mut reader = BufReader::with_capacity(16, FragmentReader { quit: &quit, calls: 0 });
        let mut request = Vec::new();
        assert!(!read_request(&mut reader, &quit, &mut request).unwrap());
        assert_eq!(request.as_slice(), b"{\"cmd\":\"status");
        assert_eq!(reader.get_ref().calls, 4);

        quit.store(false, Ordering::Release);
        let mut writer = FragmentWriter {
            quit: &quit,
            written: Vec::new(),
        };
        assert!(!write_response(&mut writer, &quit, b"{\"event\":\"status\"}\n").unwrap());
        assert_eq!(writer.written.as_slice(), b"{\"e");
    }
}
