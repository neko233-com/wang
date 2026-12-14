## Why

A D3D12 sprite-only probe and a WGL Canvas particle probe do not show the original D3D12 particle pipeline accepting the true particle stream with the same game and atlas.

## What Changes

- Allow the existing locked Demo2D probe to select both D3D12 and Canvas particles.
- Compile the original sprite and particle HLSL using Windows SDK FXC and embed the original resource IDs.
- Reuse the actual emitter and existing typed GPU acceptance, including color/position, replay and clear.

## Capabilities

### Modified Capabilities

- `interpreter`: add the real Windows D3D12 Canvas consuming proof.

## Impact

Windows scratch test and docs only. No WGL fallback, public ABI change, consumer edit, installer or release.
