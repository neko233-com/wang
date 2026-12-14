# Windows CLI archive watch verification

- Machine: NEKO233, x64 Windows MSVC; base `e028ccb3d2d1f26523453f0c3330c6cc037c5d62`.
- Verified old CLI SHA-256: `C6FC3C9CD5078B7BFFF156E7DC80C1E3E0ABFF29C655C8A529030DBFBF1108E4`.
- Patched local CLI SHA-256: `3E523FDFC93900A842C89C62054D4F87D26335D70CB2AB1E486BE7EDE9D2FECE`.

## Paired process observation

Pack two ordinary programs with `wang build-lib` from the same entry, each printing a generation label, a hot counter and an ordinary counter. The two archives were both 475 bytes and had distinct SHA-256 digests (`38C1A96E99CC2D743D2BE4BA5435A0DBA31424CB060E88A6336AE8FB0C4B3FD3`, `9ADC94178FFC294C9107737E27377E2157FA02732722380320A18FFA16CBEAF5`). In each real hidden `wang run live.wanglib --watch` process, touch the live file without changing its bytes, then atomically move the new archive over it with the same length and exact Windows write time. Only the third valid version exits.

| Action | Old CLI (PID 51304) | Patched CLI (PID 53584) |
| --- | --- | --- |
| Touch, identical bytes | `v1:108:8 → v1:109:1`: ordinary counter reset | `v1:108:8 → v1:109:9`: no restart |
| Replace, equal time and length | 12 subsequent ticks still on v1, through `v1:130:22` | `v1:119:19 → v2:120:1`: code changed, hot counter continued |
| Later ordinary replacement | `v3:134:1`, `v3:135:2`, exit 0 | `v3:134:1`, `v3:135:2`, exit 0 |

## Tracked focused regressions

- `cargo test --locked --offline -p wang-cli --test watch_archive -- --nocapture`: 1 passed. In PID 46476, the test also removed/restored byte-identical input after a temporary read failure; it kept the ordinary counter and did not enqueue on idle polls. After same-mtime/same-length v2 began at `v2:154:1`, a well-typed archive changing the hot integer to a string was rejected, with the old entry continuing and no invalid execution. The next compatible archive recovered at `v3:177:1` on the same PID and exited normally. All output lines check contiguous hot state and only one ordinary reset per actual accepted generation. The test reads the existing unterminated archive rollback message without waiting on a newline; this does not change diagnostic output.
- `cargo test --locked --offline -p wang-core --lib wanglib::watch::tests -- --nocapture`: 1 passed; controlled content change at rewind tests comparing and acknowledging only bytes passed to the decoder.
- `openspec validate archive-watch-content-identity --strict`, `openspec validate hot-reload-modules --type spec --strict`, and `git diff --check` passed.

Scope: CLI `.wanglib` watcher only. No native host changes or tests, ABI or policy changes, mobile testing, full/cross-platform runs, performance claim, or guarantee of observing intermediate versions.
