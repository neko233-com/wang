## ADDED Requirements

### Requirement: R4-response — exact in-memory response bytes

For ordinary status and media text, `Http.Response(status, media, body)` MUST emit the VM's HTTP/1.1 status line, Content-Type, Content-Length and Connection: close fields with CRLF, a blank CRLF, then the original body. The length MUST count UTF-8 bytes, including U+0000. No header literal terminators, trailing padding or other bytes may be inserted. This is text construction, not network I/O.

#### Scenario: Empty and ASCII responses

- **WHEN** the caller supplies a 204 empty body or the three router responses
- **THEN** the byte counts are respectively 0, 2, 14 and 9; the first body starts immediately after the last header separator and contains no bytes.

#### Scenario: Body containing multiple scalar widths and NUL

- **WHEN** the caller supplies `猫🙂` or `a\0b\r\n猫🙂` as Wang text
- **THEN** Content-Length is respectively 7 or 12, and the exact body bytes including the suffix after the NUL are retained.
