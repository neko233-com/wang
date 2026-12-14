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
