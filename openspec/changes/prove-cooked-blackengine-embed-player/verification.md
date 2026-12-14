# Verification

NEKO233 Windows x64 with MSVC 14.44, Wang probe base `404e989`, BlackEngine `e327269880170ce1f89eb864b68b651c4beb895f` and its locally pinned Demo3D `f9b541a406c63b11ec42c9849e5071852d42b26f`. Run `pwsh -NoProfile -File tests/blackengine-windows-embed.ps1 -BlackEngine <trusted-local-checkout> -CookedPlayer` in an x64 MSVC developer PowerShell with Node available. No project checkout is changed.

The official default graph and cookers produced 21,678 BE2 triangles with actor slots 0 through 4; scene SHA-256 `42C205ACB186228725AB184E451B988F54690A0987DB3A5184EB2AFA663C8E09` equals BlackEngine's documented template output. Paired texture validation succeeded for the real 8x8x2 BTX2, SHA-256 `0F4289030E102E9059A7B8AAF9ECCE97B53A795EA1A3086DBA08F261E497BF21`. The 10-module Wang archive and both resources are linked in the independent EXE.

Launched the EXE with no arguments from a fresh directory containing only the EXE and matching `wang_embed.dll`. NVIDIA RTX 5070 Ti / GL 4.6 ran the unchanged BlackEngine WGL and shaders without a visible HWND. Actual emitted keyboard mapping received right/space/R from messages sent only to this process. At 320x320 the 24-tick walk reached x=1.92 and changed 1,815 pixels, pick-up hid the target and scored 1 while changing 1,116 pixels, and reset reproduced the full BGRA bytes. Exit 0.

This is a bounded Windows GPU acceptance prototype. No original production Windows player, MSI, packaging lifecycle, visible user controls, audio, resources updater, save/hot migration or other backend was exercised.
