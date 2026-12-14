## ADDED Requirements

### Requirement: R15-windows-consumer-canvas-particles — Real pinned Demo2D Canvas emitter

The optional Windows x64 Canvas test MUST run the consumer's production Wang emitter and use the existing Embed API for real draw rows. It MUST project them into the existing WGL draw packet and use the unchanged stock shaders, renderer and real sprite background. It MUST keep the window hidden and not modify the consumer. This evidence does not claim World particles, other backends, hot resource updates, native ABI changes or installed player compatibility.

#### Scenario: Real emitter outputs an initial burst, overlap and expiration

- **WHEN** the actual staged Demo2D emitter advances its stock default configuration to ticks 8, 32 and 56
- **THEN** live counts and deterministic hashes match the original Windows acceptance reference, and BGRA shows visible localized particles with the configured tint
- **AND** re-creating the emitter reproduces the first batch and readback and clearing the overlay restores the unchanged sprite backdrop
