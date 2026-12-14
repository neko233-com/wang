## Why

The hidden WGL boundary probe did not establish a launchable player that owns authored scene resources and reads its own input. A bounded independent Windows executable can prove that missing slice without porting or installing BlackEngine's production player.

## What Changes

- Cook the real template scene and texture using the consumer's selected graph and existing cookers, paired resource validation and pinned gameplay source.
- Link the exact archive and both cooked resources as PE RCDATA in an independent player using the existing Windows Embed DLL. Launch it from an empty execution directory except for those two binaries.
- Feed the hidden window deterministic Win32 key messages through the actual keyboard emitter, render with the actual WGL emitter, and verify pixel changes and reset.

## Capabilities

### Modified Capabilities

- `interpreter`: add bounded real consumer evidence for a standalone Windows executable.

## Impact

Windows-only test glue and migration documentation. No installed player, external repository edits, public ABI, visible window, user files or deployment.
