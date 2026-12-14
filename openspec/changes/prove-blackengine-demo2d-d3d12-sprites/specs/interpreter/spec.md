## ADDED Requirements

### Requirement: R18-windows-consumer-d3d12-sprites — Pinned Demo2D hardware sprite readback

The optional Windows D3D12 sprite probe MUST consume the pinned project's actual sprite tuples and official atlas through the existing Embed ABI, using the unchanged stock HLSL and D3D12 adapters on local hardware. It MUST remain hidden and MUST NOT fall back to software or WGL.

#### Scenario: Actual keyboard movement changes and restores the D3D12 sprite frame

- **WHEN** the pinned Demo2D game receives right, left and reset events on its hidden window
- **THEN** validated real sprite tuples include signed facing and fractional alpha, and the stock D3D12 readback changes with gameplay
- **AND** reset reproduces the original tuple values and the original D3D12 BGRA bytes; neither visible presentation nor cross-renderer equality is claimed
