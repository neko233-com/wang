## ADDED Requirements

### Requirement: Text and byte decode boundaries

`Crypto.HexDecode` and `Crypto.HexDecodeBytes` MUST trim only leading and trailing Unicode White_Space, accept either ASCII hex case and reject an odd byte count or any invalid digit. Empty input including trimmed whitespace succeeds. `Crypto.Base64Decode` MUST keep its existing standard alphabet, canonical padding and zero trailing bits without trimming or fallback. Invalid encodings fail before returning a value.

#### Scenario: Complete invalid hex pair
- **WHEN** either hex API decodes `41zz42`
- **THEN** the call fails with its own `crypto.hex_decode:` or `crypto.hex_decode_bytes:` diagnostic, not an empty or partial result

#### Scenario: Standard Base64 spelling
- **WHEN** decoding `Zg==`, `Zg`, `Zh==`, `Zm9=`, `_w==` or a spelling with leading whitespace
- **THEN** only the first spelling succeeds, producing `f`; each other call fails with `crypto.base64_decode:`

### Requirement: Encoded bytes that are not text

For valid encodings, `Crypto.HexDecode` and `Crypto.Base64Decode` MUST decode the payload like Rust `String::from_utf8_lossy`, preserving valid UTF-8 including NUL and BOM. `Crypto.HexDecodeBytes` MUST return the exact original bytes. This does not change strict `AsString`, raw compression buffers or explicit binary codecs.

#### Scenario: Split invalid prefix and valid remainder
- **WHEN** decoding `f09f4142` or `8J9BQg==` as text
- **THEN** the text consists of one U+FFFD followed by AB, whereas byte decoding the hex produces all four input bytes

#### Scenario: Empty or valid text
- **WHEN** decoding empty text or an encoding of EF BB BF 00
- **THEN** the respective results are the empty string and U+FEFF followed by U+0000, not a missing value or a trimmed string
