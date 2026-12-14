# Verification

NEKO233, Windows x64 and MSVC 14.44, Wang base `c692ccd`, BlackEngine `e327269880170ce1f89eb864b68b651c4beb895f`, pinned Demo3D `f9b541a406c63b11ec42c9849e5071852d42b26f`. Ran the targeted `pwsh -NoProfile -File tests/blackengine-windows-embed.ps1 -BlackEngine <trusted-local-checkout> -CookedPlayer -D3D12` in the Windows SDK/MSVC environment. Existing FXC 10.0.26100 compiled the actual shader sources; embedded both DXBC resources. The EXE ran with only its matching DLL in the scratch runtime directory.

Actual adapter: NVIDIA GeForce RTX 5070 Ti, hardware=1, feature level 12_0. With the original 21,678-triangle scene and 8x8x2 texture, GPU readback at 320x320 changed 1,815 pixels after the right-key input, 1,116 after pickup, then restored the baseline BGRA bytes after reset. All six swap calls reported success while the HWND stayed hidden; the process exited 0. No WARP or WGL fallback. Equal changed-pixel counts in the prior WGL run are not evidence of byte-for-byte equivalence between backends.

No repeat of the full workspace, other platforms, visible presentation, device-loss recovery, authored optional branches, original player packaging, installation, BES1 or consumer modifications.
