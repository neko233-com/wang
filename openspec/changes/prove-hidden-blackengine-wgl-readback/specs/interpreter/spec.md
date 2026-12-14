## ADDED Requirements

### Requirement: R11-windows-consumer-hidden-wgl — Actual presentation boundary readback

A Windows x64 opt-in consuming probe MUST compile the consumer's unmodified WGL emitter and shaders, supply actual Wang geometry and poses using the existing Embed ABI, and verify rendered pixels before claiming this presentation boundary works. The probe MUST keep the surface hidden and use no renderer fallback, consumer checkout writes, installers or deployment. This does not assert actual player packaging, visible interaction, an authored gameplay scene or other backends.

#### Scenario: Real gameplay controls pixels on a hidden Windows surface

- **WHEN** the Windows base scene and staged Demo3D poses are consumed by the unchanged BlackEngine WGL adapter on a hardware pixel format
- **THEN** the framebuffer contains non-clear pixels, changes with actual program-driven orbit and returns byte-for-byte to baseline after the gameplay reset
- **AND** the HWND is hidden throughout the probe
