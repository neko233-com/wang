# Windows native plugin archive content verification

NEKO233 x64 Windows MSVC. Shared CLI observer base `1ad21d2589d2fa05be7c61d0cb6dbfce7c779866`. The isolated old host was compiled from `e028ccb3d2d1f26523453f0c3330c6cc037c5d62`. Both self-linked/default `bin-aot` players were created using the identical verified compiler SHA-256 `C6FC3C9CD5078B7BFFF156E7DC80C1E3E0ABFF29C655C8A529030DBFBF1108E4`, with `WANG_HOST_RUNTIME` set to the exact local DLL during packaging. The player directory and runtime CWD contained no host sibling DLL. Only the bundled Rust host changed; no C bootstrap, ABI, archive format, policy or one-shot change.

| Windows artifact | Old SHA-256 | Patched SHA-256 |
| --- | --- | --- |
| `wang_host.dll` | `9E3C9478DF1E8763B86DDFE1CD12412B3606446B37E47436B9704D7AC3B1C31A` | `C7AF5C0B7D2478E80B5DACE6A232700CD172321CE4F59B610044C2856D316BFF` |
| Bundled self-linked player | `EAF8022307BB92F2FBA18BF5A24D3D87DD0601EDE983A809F031CB360957BD94` | `681075715B2B2EC77F0548429C1079732160ABFA5D64417FF87CF40E8414A461` |

A no-plugin launch printed the native sentinel and exited zero; the watch process printed only plugin stdout and `[wang-host]` diagnostics. Both ordinary v1/v2 archive pairs were exactly 475 bytes and matched by digest across runs: `38C1A96E99CC2D743D2BE4BA5435A0DBA31424CB060E88A6336AE8FB0C4B3FD3` and `9ADC94178FFC294C9107737E27377E2157FA02732722380320A18FFA16CBEAF5`. Touch v1 only, then atomically replace with v2 preserving that exact write time and length. Only v3 exits.

| Action | Old PID 43364 | Patched PID 56500 |
| --- | --- | --- |
| Touch, identical bytes | `v1:108:8 → v1:109:1`: ordinary state reset | `v1:108:8 → v1:109:9`: no restart |
| Different archive, equal length and time | Stayed on v1 for 12 more lines, through `v1:130:22` | `v1:119:19 → v2:120:1`: code switched, hot counter continued |
| Compatible recovery and process exit | `v3:134:1`, `v3:135:2`; zero | `v3:131:1`, `v3:132:2`; zero |

Focused tracked proof: `pwsh -NoProfile -File scripts/verify-player-reload.ps1 -Wang <compiler.exe> -Player <default-bundled-player.exe>`. Same native PID 56824 kept ordinary state on metadata touch, ran `v2:116:1` with retained hot state, rejected an otherwise well-typed incompatible hot declaration and kept serving through `v2:124:9`, then recovered at `v3:127:1` and exited zero. A separate `WANG_PLUGIN_ONCE=1` launch produced cold counters 901–902 without a watcher. Both exited with the process-owned extraction directory empty. The proof requires actual stdout from the replacement, not just queue logs.

Targeted MSVC checks: `cargo test --locked --offline -p wang-core --lib wanglib::watch::tests -- --nocapture` (three passed: exact re-read identity, cooperative cancel during each pass, normal desktop target selection). The shared CLI regression `cargo test --locked --offline -p wang-cli --test watch_archive -- --nocapture` passed 1/1. Strict scoped OpenSpec and diff checks passed. No full/cross/mobile testing, arbitrary I/O rollback, OS-blocked read cancellation, or idle performance claim.
