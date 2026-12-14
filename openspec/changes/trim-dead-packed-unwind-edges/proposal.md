## Why

A discarded runtime feature can point to a shared Windows unwind table. Counting every reference or external definition as live before marking makes the shared table bring that feature back into an otherwise unrelated application.

## What Changes

- Keep owner-specific unwind edges separate from address-taking during reachability.
- Materialize only eligible records after marking; keep a genuinely addressed table intact.
- Link real COFF fixtures through the default PE self-linker, checking final imports and unwind records as well as input statistics.

## Capabilities

### Modified Capabilities
- `module-trimming`: Windows x64 runtime section reachability.

## Impact

Only the self-linker reachability module and its focused tests, native retention notes and this specification. No runtime source, ABI, compiler front end, generated-user roots or toolchain changes.
