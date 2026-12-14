## ADDED Requirements

### Requirement: Strict text from incremental byte windows

Pure Wang `utf8.decoder()` MUST create a fresh Decoder. Its `feed_window(data: bytes, offset: int32, length: int32, max_chunk_bytes: int32)` and `finish()` return Decoded with ok: bool, code: string, at: int64 and text: string. Success means true, empty code, at −1 and only complete scalars, possibly no text. Validate the full selected input before delivery. Preserve NUL and BOM. Copy at most three unfinished bytes between calls; never retain input.

#### Scenario: Reused buffers spanning a scalar
- **WHEN** the decoder accepts 41 F0 9F 8D from a window, the caller rewrites the buffer, then feeds B5 from a different one-byte window
- **THEN** the first result is A and the second is U+1F375, even with a one-byte second input budget

#### Scenario: Byte stream reaches a CSV reader
- **WHEN** a valid BOM-prefixed CSV byte stream is cut inside a scalar, a quoted field or CRLF
- **THEN** passing only successful text to the existing CSV reader yields the same fields and ordering as the intact input

### Requirement: Decoder admission and retry

An open decoder MUST reject invalid windows, negative budgets, lengths exceeding the supplied byte budget, and logical input positions beyond int64, in that order, with invalid_window, invalid_limit, chunk_too_long or stream_too_long. After UTF-8 validation, reject complete output exceeding int32 bytes with output_too_large. These failures return false, empty text, at −1 and consume nothing. The budget counts only the new input, never the saved suffix.

#### Scenario: Empty and refused chunks do not consume a suffix
- **WHEN** a valid lead byte is followed by an empty window, a refused window and then the correct continuation
- **THEN** the empty call succeeds without text, the refusal has no text and the final scalar appears once on retry

### Requirement: Decoder error position and lifecycle

Malformed bytes or an incomplete sequence at finish MUST fail permanently with false, invalid_utf8, empty text and the zero-based logical stream byte offset of the first bad sequence's lead. All later calls return that error. No valid prefix of the rejected call is delivered; earlier deliveries stand. Successful finish MUST return empty success repeatedly; subsequent input, even empty or invalid, returns false, finished, at −1 and empty text without reopening.

#### Scenario: Later invalid sequence in the same call
- **WHEN** 41 E8 is followed by 8C B6 42 ED A0 80
- **THEN** the first call delivers A and the second reports invalid_utf8 at 5 without returning any text

#### Scenario: Truncated final scalar
- **WHEN** after delivering 61 the decoder accepts F0 9F and the caller finishes
- **THEN** the failure remains at byte 1 on repeated finish and feed calls
