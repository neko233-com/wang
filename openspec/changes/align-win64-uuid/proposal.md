## Why

The current Windows freestanding UUID code fills 16 bytes from the byte index alone. Valid callers get the same ID for every call of each version. The v7 prefix also contains no clock reading. The existing smoke example checks only the output length. This breaks the shared runtime contract for game assets and events (PLAN P0 runtime).

## What Changes

- Generate fresh bytes for each Win64 self-linked v4/v7 call using the system random source, and encode the wall-clock millisecond field of v7.
- Preserve the existing Wang signatures, shared lowercase formatter and version/variant masks. Clarify public limits and check both modes of the VM and the real PE against the same structural oracle.
- Keep hosted runtimes, the interpreter, external ABI and the other runtime objects unchanged. This is not a security API or a new uniqueness/monotonicity guarantee.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `stdlib-platform`: apply R1-uuid to freestanding Win64 and specify what the Windows sample demonstrates.

## Impact

Only `crates/wang-aot/src/runtime_types.c` changes production code. Tests use `crates/wang-cli/tests/uuid_windows.rs` and `support/uuid_windows.wang`. User-facing text is limited to the two README UUID notes and `docs/stdlib.md`. Rebuild the ignored types object and consuming CLI before validation. No dependency or package changes.
