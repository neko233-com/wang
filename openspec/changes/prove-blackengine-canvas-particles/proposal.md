## Why

Real 2D sprite coverage does not test the optional particles path. BlackEngine already has a production Canvas emitter, staged entry points, original hardware renderer and independent expected hashes, but the consumer's old C++ bridge reads private WValue fields.

## What Changes

- Enable the official Windows test emitter configuration in a private copy of the exact pinned Demo2D template.
- Exercise the actual staged emitter through unchanged Embed, validate its real draw rows and apply the existing Canvas projection to the existing WGL input.
- Validate hardware readback with the real sprite backdrop, matching production hashes, localized tint, deterministic replay and removal.

## Capabilities

### Modified Capabilities

- `interpreter`: add real Canvas consumer evidence for Windows using the current Embed ABI.

## Impact

Wang test glue and docs only. No original BlackEngine edits, new public contracts, fallback, release, installation or other platforms.
