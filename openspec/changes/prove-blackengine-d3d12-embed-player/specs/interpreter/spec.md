## ADDED Requirements

### Requirement: R13-windows-consumer-d3d12-readback — Hardware D3D12 for the same cooked player

The optional Windows x64 D3D12 consuming probe MUST use the original BlackEngine HLSL and presentation emitters with the same cooked scene, texture and checked Embed gameplay as the WGL probe. It MUST compile with the installed SDK, remain hidden, and reject unavailable D3D12 rather than falling back to WGL or software. Neither change to the release package nor device-loss recovery is implied.

#### Scenario: The independent cooked player draws through local D3D12 hardware

- **WHEN** the player opens its embedded shaders and cooked resources in an independent hidden process and receives the existing right, pick-up and reset inputs
- **THEN** its D3D12 readback must change with the two input outcomes and reset to its own original BGRA bytes
- **AND** no visible presentation or bytewise agreement between render backends is claimed
