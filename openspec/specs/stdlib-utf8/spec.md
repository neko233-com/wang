# stdlib-utf8 — utf8 [partial]

## Purpose

Define the optional utf8 package, its data boundaries and failure behavior. Pending consolidated verification.

## Requirements

### Requirement: Strict UTF-8 scalar boundaries

The Wang package utf8 MUST validate bytes before text conversion. It SHALL count Unicode scalars, reject isolated continuation bytes, overlong forms, surrogates, incomplete sequences and values above U+10FFFF, and locate the first invalid sequence by its starting byte. Zero bytes and noncharacters are valid scalars.

#### Scenario: Invalid suffix
- **WHEN** an ASCII prefix of length three is followed by an incomplete four-byte sequence
- **THEN** the first error is at byte 3, count returns -1, and validation does not throw

### Requirement: Scalar codec and incremental validation

The package MUST encode a single valid scalar and read one at a byte offset. Chunk validation MUST preserve pending continuation constraints, count only complete scalars and report a sticky first failure with an absolute byte offset. Finishing a partial sequence fails; successful finish is idempotent and prevents further input.

#### Scenario: Restricted second byte across chunks
- **WHEN** a chunk ending with ED is followed by A0 80
- **THEN** validation fails at the position of ED even though all continuation bytes have the right high bits

### Requirement: Caller-owned UTF-8 scalar writes

Wang utf8.put_scalar(data, offset, point) MUST write a valid scalar without creating a new output buffer and return its byte width. Invalid offsets, insufficient space or non-scalars MUST return zero with no mutation. Bounds checks MUST handle all int32 inputs without overflow.

#### Scenario: Checked writes
- **WHEN** U+10FFFF is written to a three-byte tail and then to a four-byte tail
- **THEN** the short write returns zero without mutation and the exact write emits F4 8F BF BF without changing earlier bytes

### Requirement: Window-bounded UTF-8 scalar reads

Wang utf8.read_window(data, offset, length) MUST decode only the first scalar in the declared byte window. Invalid or empty windows, malformed or truncated input MUST return point -1 and size 0. The reader MUST NOT read outside the window or overflow on int32 arguments.

#### Scenario: Continuation in the next field
- **WHEN** the window includes F4 8F BF but the next BF is outside it
- **THEN** the reader returns point -1 and size 0 even though the adjacent byte would complete U+10FFFF

### Requirement: Incremental UTF-8 validation of byte windows

Validator.feed_window(chunk, offset, length) MUST validate only the selected bytes without retaining input, preserve partial sequences, and report sticky failures at logical stream offsets. Invalid int32 windows MUST return false without advancing or poisoning the stream. An open, nonfailed stream SHALL accept empty windows including at buffer end. Closed or failed streams SHALL refuse all input.

#### Scenario: Retry a caller error during an incomplete sequence
- **WHEN** a valid window ends during a scalar, an invalid window is attempted and the remaining bytes are fed in a valid window
- **THEN** the caller error consumes nothing and the scalar completes once, independent of surrounding guard bytes

#### Scenario: Sticky logical error in noncontiguous windows
- **WHEN** the stream receives 61 ED and then A0 80 from nonzero offsets in separate buffers
- **THEN** validation fails at logical byte 1 with one completed scalar and further feeds cannot move the error

### Requirement: Explicit byte field transcoding

Pure Wang utf8 MUST expose `to_utf16_le`, `to_utf16_be`, `from_utf16_le`, `from_utf16_be` with `(data: bytes, offset: int32, length: int32, max_bytes: int32) -> Transcoded`. The other encoding is UTF-8. Each selected field starts on any byte, without reading past its end. Preserve every scalar, including NUL, U+FEFF and noncharacters. No signature handling, order inference, normalization, substitution or termination.

#### Scenario: Paired units at odd byte offsets
- **WHEN** decoding the eight bytes `41 00 36 83 3C D8 75 DF` at byte 1 of a larger LE buffer
- **THEN** output is `41 E8 8C B6 F0 9F 8D B5`, which converts to BE `00 41 83 36 D8 3C DF 75`

### Requirement: Strict conversion failure positions

MUST reject invalid windows first (`invalid_window`), then negative budgets (`invalid_limit`), malformed source (`invalid_utf8` or `invalid_utf16`), then excess output (`byte_limit`). Follow existing UTF-8 rules. Reject incomplete UTF-16 units and unpaired surrogates. For malformed data, at is the first invalid sequence's absolute zero-based byte start (the high surrogate for a bad pair); otherwise −1.

#### Scenario: Do not borrow a following code unit
- **WHEN** the LE window at byte 1 contains only `41 00 36 83 3C D8`, with the low surrogate still present after the window and a zero output budget
- **THEN** reject as invalid_utf16 at absolute byte 5, not as byte_limit, and return no data

### Requirement: All-or-nothing conversion budget

`Transcoded { ok: bool, code: string, at: int32, data: bytes }` MUST return independent bytes and empty code on success; otherwise ok=false with empty data. Check the entire field and exact output length without overflow before allocating the payload. Do not mutate or retain input, create intermediate strings or allocate per-scalar objects. Keep source stable. A second-pass inconsistency returns input_changed; concurrent edits are unsupported.

#### Scenario: Literal signature and zero
- **WHEN** encoding UTF-8 `EF BB BF 00 41` to UTF-16BE with five and then six output bytes allowed
- **THEN** the first call fails with byte_limit, the second returns `FE FF 00 00 00 41`, and decoding restores the exact original bytes

#### Scenario: Empty field
- **WHEN** converting zero bytes at the end of the input with budget zero
- **THEN** return ok=true, empty data, empty code and at=−1
