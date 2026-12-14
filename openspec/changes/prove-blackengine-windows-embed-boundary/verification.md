# Windows verification

NEKO233 Windows x64 and MSVC 14.44, Wang base `f766785`, locally checked BlackEngine `e327269880170ce1f89eb864b68b651c4beb895f`. Built a fresh Wang CLI and Embed DLL using `cargo build --locked --offline -p wang-cli -p wang-embed`. Then ran `pwsh -NoProfile -File tests/blackengine-windows-embed.ps1 -BlackEngine <local-checkout>` in the MSVC environment. The actual source archive had 19 modules. The host compiled with C++17 `/W4 /WX`, using the import library and exact DLL from that build.

Observed: valid RGB24 `0x123456`, both invalid override cases preserve it, missing override resets; step deadline `24159195140`, button event `42278586880`, yaw 90 degrees at 1500 ms, 1077 finite geometry floats, and out-of-range sequence indexing rejected. A bad archive left the same engine and state serving, and handles were released and checked stale. Script exited 0.

The consumer checkout retained only its pre-existing modified Demo2D gitlink; no external repository edits, installer, visible window, network, GPU run, project state migration or cross-platform validation occurred. No public ABI change.
