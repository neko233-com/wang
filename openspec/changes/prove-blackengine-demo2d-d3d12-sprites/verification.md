# Verification

NEKO233 Windows x64 with MSVC 14.44 and installed x64 FXC, Wang detached base `58f460832b2e4bc6f81668165e3247a24e8b20f0`. Built the CLI and Embed DLL in this workspace with `cargo build --locked --offline -p wang-cli -p wang-embed`. Consumer `e327269880170ce1f89eb864b68b651c4beb895f`, pinned local Demo2D `f60e3906d08d3048f8e6c15f2a6c6b5b81b81edd`. Only the targeted `pwsh -NoProfile -File tests/blackengine-windows-sprites.ps1 -BlackEngine <trusted-local-checkout> -D3D12` was run.

It staged five real Wang modules and used the official 512x512 BTX1 atlas with SHA-256 `D92011563857241073F96DE886885AD5E81BF40EB83DF12FAFE0EA4A1FB243D0`. The original FXC recipe emitted the Sprite DXBC, linked as resources 305/306; the original D3D12 wrapper reported NVIDIA GeForce RTX 5070 Ti, hardware=1, feature level 12_0. At 320x240, the actual input sequence gave 97/76/79 instances, x=64/82.4/76.2667, negative width for the left-facing hero and fractional alpha. It changed 51,558 and 26,448 pixels, then reset both tuple values and that renderer's full BGRA bytes. All four swaps reported success with the HWND still hidden, exit 0.

No window was shown, no installer or production player was used, and no external checkout write, ABI change, 2D particle validation, cross-renderer byte comparison or broader suite was performed.
