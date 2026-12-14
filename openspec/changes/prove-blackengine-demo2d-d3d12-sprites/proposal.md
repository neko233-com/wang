## Why

The real Demo2D sprite stream was consumed on WGL, and D3D12 was exercised on the 3D mesh path. Neither proves the distinct original D3D12 atlas and instanced sprite pipeline with real 2D game input.

## What Changes

- Add a targeted optional D3D12 mode to the existing pinned Windows Embed sprite runner; leave WGL as its default.
- Use original D3D12 emitters, actual Sprite DXBC, the official atlas and Wang's existing public Embed API.
- Require real hidden GPU readback for movement, facing and reset; make no installer or renderer-equivalence claim.

## Capabilities

### Modified Capabilities

- `interpreter`: scoped independent consumer evidence for 2D D3D12.

## Impact

Windows-only tests and documentation. No public ABI, BlackEngine changes, user files, packages or deployment.
