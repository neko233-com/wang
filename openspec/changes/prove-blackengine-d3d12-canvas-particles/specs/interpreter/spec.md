## ADDED Requirements

### Requirement: R19-windows-consumer-d3d12-canvas — Pinned hardware Canvas particle readback

The optional Windows D3D12 Canvas probe MUST use real rows from the pinned Demo2D production emitter and original shader and hardware adapter. It MUST use the existing Embed ABI and remain hidden without a WGL or software fallback.

#### Scenario: Stock D3D12 particle overlay draws and clears on the real sprite layer

- **WHEN** the actual staged Canvas emitter advances to ticks 8, 32 and 56 using its default validation configuration
- **THEN** the live counts and hashes match the original Windows reference, and hidden D3D12 pixels obey the tint and initial position bounds
- **AND** reproducing the first burst matches its previous rows and BGRA, while an empty overlay restores all background bytes
