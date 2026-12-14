## Design

Reuse the actual pinned Demo2D scratch stage, keyboard, asset cooking and validated eight-scalar tuples. In the optional `-D3D12` build, use untouched `emit-hlsl.ps1 -Sprites` with local x64 FXC, add the standard DXBC resources 305/306, and compile original `emit-d3d12.ps1` / `emit-recovery.ps1` with the sprite profile. The original renderer requires local feature-level 12_0 hardware and uploads the two float4 lanes as an instanced quad stream. The executable contains no fallback WGL renderer in this mode.

Run one hidden EXE with only the matching DLL beside it. Validate its original centered background tuple, right/left state, negative facing width and actual fractional alpha. Verify pixel change and bytewise D3D12 reset independently of DXGI swap success; no visible Windows interaction or bytewise cross-renderer match is inferred. Particle mode remains separate.
