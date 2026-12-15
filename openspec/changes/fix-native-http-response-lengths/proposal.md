## Why

Win64 sends three independently maintained lengths to the length-aware string constructor. The CRLF header fragments include literal terminators and one count even exceeds the literal storage. A legal response is therefore not necessarily the string promised by Http.Response.

## What Changes

- Bind the three fragment lengths to their arrays. Preserve status, MIME text, body, content byte count and public ABI.
- Check ordinary response strings against an independent byte oracle without connecting to any server.

## Capabilities

### Modified Capabilities

- `stdlib-platform`: exact response construction in memory.

## Impact

Only the Win64 Types implementation, one consumer fixture, user reference and scoped specs. No I/O capabilities, HTTP parser or server changes.
