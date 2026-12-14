## Why

A pull can update Windows process-text handling or Arena storage while leaving yesterday's ignored types object beside the tracked FS object. Hex ownership is still valid in both versions. A successful Cargo rebuild alone can therefore ship the old behavior.

## What Changes

Fingerprint the selected Windows types sources, carry that identity in its COFF object, and check it when generating the table embedded in the compiler. Add a narrow refresh for that one generated object. A missing companion still permits a partial build with the existing warning.

## Capabilities

### Modified Capabilities

- `build-profiles`: Windows x64 generated types input identity and refresh.

## Impact

The selected types asset must be rebuilt once when moving to this protocol. No new tracked binaries, external tool, language API or changes to other targets.
