## Why

The Windows MSI builder previously passed any two suitably named files to WiX, even when the caller named a different architecture. A later MSI checksum would confirm the wrong bytes without identifying the wrong target.

## What Changes

- Check the two fixed input names, PE32+ machine and executable/DLL role before starting WiX or writing an MSI.
- Default ARM64 to its target-specific release directory and provide a read-only, deterministic input receipt with explicit source/version.
- Add a local AST/reader test and a mode for an already pinned x64 CLI/host pair. Never execute payloads in this fixture.

## Impact

Affects the local Windows PowerShell packaging script and distribution spec. Existing valid x64 local build arguments stay supported. No changes to installers, signing, release workflows, published assets or other platforms.
