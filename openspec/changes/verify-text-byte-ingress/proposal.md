## Why

A caller reading the same file as text, raw bytes and encoded data needs to know when malformed UTF-8 means failure, replacement or no conversion. A positive ASCII round trip does not distinguish them. The VM is the reference. Windows native code historically skipped bad hex pairs and treated arbitrary decoded or file bytes as strings.

## What Changes

- Pin the existing public text, byte and chunk behavior with a shared Wang test entry and isolated fatal controls.
- Keep the old syntax, module names, limits, error channels and valid data. Code relying on a malformed encoding silently succeeding must pass valid data or choose an explicit binary API.
- Require a new Windows native image for parity. Earlier built executables do not acquire corrections.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `build-profiles`: reject mismatched Windows FS and types objects at the hex decoder ownership change.
- `stdlib-platform`: clarify the text and byte results of existing hex and standard Base64 APIs.
- `stdlib-fs`: clarify whole-file UTF-8, independent lossy chunks and unchanged bytes.

## Impact

The integrated change includes the Wang fixture, native runtime corrections, the tracked FS object, a build-time role check, these specs, evidence and user documentation. The generated types, sync and log objects remain local. It does not change the public ABI or claim the entire strings contract.
