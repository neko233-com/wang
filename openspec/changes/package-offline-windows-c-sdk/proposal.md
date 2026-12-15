## Why

The Windows CLI/MSI carries the native launcher host, not the embedding C SDK.
An external C developer needs the public header, actual DLL import library,
matching DLL, and license as an independently usable bundle rather than files
discovered in a developer's warm build tree.

## What Changes

- Add offline packaging for the Windows x64 checked C ABI v1 SDK.
- Require an independently reviewed source and digest binding for all inputs.
- Publish one reproducible, non-replacing ZIP and report its SHA-256.

## Impact

No release workflow, installer, system settings, native ABI or runtime changes.
Hashes bind bytes to the caller's approved record, not to an authenticated publisher.
No other platform or redistribution audit is in scope.
