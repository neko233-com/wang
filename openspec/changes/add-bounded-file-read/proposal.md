## Why

Game tooling should be able to admit a binary asset against a byte budget before decoding it. A whole-file read followed by a length check can already have consumed too much memory, and a separate stat cannot bound reads from a changing file.

## What changes

- Add `fs.read_byte_buf_limited(path: string, max_bytes: int64) -> BoundedByteRead` and its checked `Sys.FsReadHexLimited` bridge for the Windows interpreter and default Win64 MSVC native path.
- Require an inclusive 0–1,048,576 byte budget. Inspect and read the same held file, use at most one additional byte to distinguish exact EOF from excess, and never expose a partial result.
- Demonstrate budget refusal and one atomic level asset publication in the separately invoked level migration example.

## Impact

This is an additive Windows-only operation. Existing whole-file byte, text, lock, and atomic write APIs retain their behavior. No new public host ABI entry, snapshot semantics, network guarantee, or cross-platform acceptance.
