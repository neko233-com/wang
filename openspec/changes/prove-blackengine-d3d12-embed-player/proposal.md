## Why

The detached cooked player proved the Windows WGL path but not the other original graphics backend. D3D12 is an independent production path and already exposes the same game-facing presentation methods. A hidden hardware probe can check resource layout and frame data without changing the consumer repository or external ABI.

## What Changes

- Opt in to D3D12 when launching the existing isolated cooked player; keep WGL as the default.
- Build the original HLSL with the installed SDK, use the original hardware adapter and device wrapper, and verify pixel changes and exact reset through D3D12's readback.
- Record that snapshots, presentation on visible windows, device-loss recovery and the original release build remain separate.

## Capabilities

### Modified Capabilities

- `interpreter`: add Windows-only D3D12 consumer evidence using the existing Embed boundary.

## Impact

Only Wang test glue and documentation. No renderer rewrite, ABI, fallback, new installation or consumer repo writes.
