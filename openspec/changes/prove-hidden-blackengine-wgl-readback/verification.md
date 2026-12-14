# Verification

NEKO233 Windows x64, MSVC 14.44, Wang probe base `6b87bda`, BlackEngine `e327269880170ce1f89eb864b68b651c4beb895f`, locally pinned Demo3D `f9b541a406c63b11ec42c9849e5071852d42b26f`. Command: `pwsh -NoProfile -File tests/blackengine-windows-embed.ps1 -BlackEngine <trusted-local-checkout> -Gameplay -Wgl` in MSVC developer PowerShell. The matching locally built CLI and Wang Embed DLL were unchanged.

The actual BeWGL renderer reported `NVIDIA GeForce RTX 5070 Ti/PCIe/SSE2 4.6.0 NVIDIA 610.88` and passed its hardware format check. At 192x192, the Wang base scene uploaded 96 vertices and 16,098 pixels differed from clear. Receiving a real Demo3D orbit input changed 5,153 pixels; after the real reset, all BGRA bytes matched the initial frame. The renderer's draw, readback and SwapBuffers completed with the HWND verified hidden throughout. The process exited 0.

No consumer writes, visible presentation, installer, network, real packaged player, D3D12, cooked project geometry/actors, assets/updates, or BES1 migration were exercised. Existing journal output was disabled with the consumer's frame-count guard. The ordinary consumer ABI and shader/renderer sources were not changed.
