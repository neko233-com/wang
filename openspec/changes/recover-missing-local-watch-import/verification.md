# Windows source-watch verification

Base: `dd2098a006f4ccaa2359dc35b812b91d4e22039e`, NEKO233 x64 Windows MSVC, offline source build. Old CLI SHA-256 `5EB8F8C6E1CB1B3CE86683F3C74815F4394594E7E72FFF33D180FAE75084B401`; patched CLI SHA-256 `8570174D0148741E5E75475CF1F370CA5B1F1B77F1A9FDFE55CF5AD6C3276C7F`.

In both processes an ordinary `main.wang` edit imported a not-yet-present `later.wang`. Both pointed the diagnostic at the import statement, kept the old hot counter, and emitted one parse miss with no semantic check. Creating only `later.wang` kept importer SHA-256 `9CBBE12509C4A3213B93AE495447B432612EFC60A95ADC4D66E0FD6BBA992406` unchanged. Both fresh `wang check --json` invocations returned `wang-check/1`, `ok: true`, two modules, two functions, and no diagnostics.

| Observation | Old PID 42532 | Patched PID 55276 |
| --- | --- | --- |
| Save only the new dependency | No attempt; old v1 through ticks 3–22 (~1.1 s worth of output) | `v1:8 → v2:9`; same process and continuous hot counter |
| Successful retry work | Needed a comment added to the importer: 0 syntax hits, 2 misses, 1 semantic check, v2:23 | Dependency-only: 1 syntax hit, 1 miss, 1 semantic check, no importer change |
| Delete and restore existing dependency | Rejected missing file, recovered v3:31 | Same v3:31 recovery; final explicit compatible root graph ended normally, exit 0 |

`cargo test --locked --offline -p wang-cli --test watch_source -- --nocapture`: 9 passed. Actual watched PID 55836 rejects a first syntactically invalid save, admits a later valid save to just that file with the same cold output `value=22`, and recovers known deletion/restore. Removing the import then editing that file does not rebuild. A separate deterministic test saves a file between failed resolution and construction of the watch snapshot and proves the save remains visible. The existing locked policy, fail-closed manifest, same timestamp content, and exact checked-hit tests also passed.

Scoped strict OpenSpec, canonical hot-reload spec and diff validation passed. The prior post-failure second loader pass was removed; counts still report their established syntax/check meanings, not a general latency metric. Scope is ordinary same-directory relative `.wang` leaves in the local root package, not discovery for missing directories, paths in dependency packages, or cross-platform evidence.
