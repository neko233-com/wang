## Design

Extend the existing opt-in sprite probe. Use the stock production settings from the original Windows acceptance test and the original `stage-game.ps1` without `-GameplayOnly` for this mode. Copy the two real local Wang emitter sources into the private stage; use the genuine `project_vfx_*` entry points and the existing APIs. The scratch bridge validates seven floats per row, applies the existing Canvas projection and clipping, and copies to the original eight-value WGL billboard. Large bounded native draw packets are heap-owned, not placed on the default Windows stack. The unmodified WGL emitter handles blend, GPU submission and RGB readback with the actual Demo2D sprite batch.

The default checks use independent hashes and the existing tint/anchor bounds. Optional bounded count is configuration, not a new ABI or a test fixture simulating particle generation. The legacy production World transform/draw sorting and hot setting glue remain independent work.
