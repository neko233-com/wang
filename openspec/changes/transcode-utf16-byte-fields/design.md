## Context

[Unicode 17 §3.9 and §3.10](https://www.unicode.org/versions/Unicode17.0.0/core-spec/chapter-3/) define the scalar representations and the two explicit UTF-16 byte orders (D96 and D97). Here, a transport has already identified the exact field, length and encoding. Applications may decide separately whether their file format consumes a signature.

## Goals / Non-Goals

Preserve every valid scalar, including supplementary and noncharacter values, without converting to host strings, guessing byte order, normalizing text, replacing errors, or relying on termination. No pointer access, platform service, file I/O, streaming conversion, Unicode segmentation or normalization.

## Decisions

- Four public names establish direction and byte order. A single internal conversion kernel shares bounds, error ordering and allocation policy. A malformed sequence points at its absolute first input byte, not the first byte where more bytes became impossible.
- Extract the existing UTF-8 scalar reader's integer core for reuse without per-scalar result objects. For UTF-16, read each pair of bytes at its actual position. Combine a high and low surrogate into one scalar and reject an invalid or incomplete pair at the high surrogate. A trailing single byte not in a pair is a truncated code unit.
- Validate by subtracting from the available input bytes before adding offsets. Preflight the full selected field using int64 for exact output length. At most two output bytes per input byte are needed in either direction. Compare to a nonnegative int32 byte budget before narrowing and allocating one output payload. On success, read the source again to write directly to that payload. Input and returned bytes are independent.

## Risks / Trade-offs

Two linear passes trade another scan for precise sizing and no partial data. The budget limits the output payload, not input work, result metadata or total memory. Callers keep the source stable through both passes. Existing scalar/validator behavior remains covered by the package group. Removing this additive API requires reverting the example and its tests together; previous consumers need no migration.
