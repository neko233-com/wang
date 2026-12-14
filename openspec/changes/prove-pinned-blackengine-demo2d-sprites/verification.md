# Verification

NEKO233 Windows x64, MSVC 14.44, new Wang detached worktree from `318dafa` with existing local Wang CLI/DLL, BlackEngine `e327269880170ce1f89eb864b68b651c4beb895f`. The catalog selects `f60e3906d08d3048f8e6c15f2a6c6b5b81b81edd`; that object was already cached locally. The live Demo2D checkout was at a different tip and was not used as a source or changed. No network operation was required.

Ran `pwsh -NoProfile -File tests/blackengine-windows-sprites.ps1 -BlackEngine <trusted-local-checkout> -Wang <matching-wang-exe> -Embed <matching-wang-dll>`. The original preparation and stage produced a 5-module Wang archive. The real BTX1 sprite atlas SHA-256 was `D92011563857241073F96DE886885AD5E81BF40EB83DF12FAFE0EA4A1FB243D0`. The GUI probe ran hidden in a two-file runtime directory, using original keyboard and WGL shader emission, NVIDIA GeForce RTX 5070 Ti / OpenGL 4.6.

Observed 97/76/79 real sprite instances at 320x240, x=64.0/82.4/76.2667, a negatively signed left-facing hero width and actual fractional alpha. The host checked all fields and observed 51,558 pixels changed by the move and 26,448 by the turn; reset reproduced the original tuple data and all BGRA bytes. Exit 0. This neither measures the renderer or ABI throughput nor validates a nonzero-angle case, particles, 2D D3D12, official installed player, visible UI, or other platforms.
