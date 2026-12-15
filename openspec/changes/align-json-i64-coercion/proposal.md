## Why

Ordinary Wang JSON already promises an integer conversion for string quantities. The VM checks the complete string; Cranelift dispatches the same call to a raw slot reader, which returns zero for strings and 0/1 for booleans. An inventory count can change simply by building the same source as a native application.

## What changes

- Route only ordinary `Json.AsI64(j)` and `j.AsI64()` through a checked primitive. Reuse the signed decimal string parser and the exact integer representation.
- Keep the ordered JSON reader, other getters, parser, writer, VM and public signatures unchanged. No new dependency or JSON syntax.
- Document the existing error policy and add a focused Windows gate. This covers one part of E03 and P0 runtime/strings, not whole JSON or cross-platform sign-off.

## Impact

New native builds stop accepting nonnumeric fields as zero or booleans as quantities. Callers depending on that behavior must check for missing fields and handle booleans explicitly. Rebuild the matching Windows Types object and CLI together; no change to the Wang archive ABI.
