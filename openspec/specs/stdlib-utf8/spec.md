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
