# Opt-in closed scalar body replay on Windows

The ordinary source-watch path is unchanged. To opt in on one process,
set `WANG_WATCH_BODY_REUSE=1`. Set `WANG_WATCH_BODY_REUSE=0` to perform
normal body checks but trace their count. With `WANG_WATCH_STATS=1`,
either value enables an extra `source-watch bodies` line containing
`checked`, `replayed` and `elapsed_us`. The latter measures the entire
function-body phase (including ordering and cloning), not the full checker.

Replay requires a still-live prior checked program, fresh import and lock
resolution, matching entry/module origins/aliases, matching selected
authorization and exact consumed lock digests. Only one imported, plain
function-only leaf file may have changed, strictly within function body
spans. Everything else, including the already checked source of a replayed
function, stays byte-identical. The checker copies only matching checked
type/resolution slots into the new generation's identical dense ID range.
Slots are not rebased. No declaration, typed IR, effect proof, or executable
is copied. The normal checker handles all dirty and unsupported bodies and
reruns global, layout, effect, ownership and other whole-project checks.

This first slice recognizes private signed 64-bit arithmetic functions with
plain local bindings, simple local assignments, and a return involving only
locals, parameters, integer literals, addition, subtraction or multiplication.
It does not replay casts, globals, calls, other scalar widths, branches,
annotations, generic bodies, ownership or tasks. Certificates are bounded,
do not own an old program, and cannot come from failed candidates.

## Fixed Windows comparison

```powershell
pwsh -NoProfile -File ./benchmarks/watch-semantic.ps1 -Wang ./target/debug/wang.exe -BodyReplay disabled
pwsh -NoProfile -File ./benchmarks/watch-semantic.ps1 -Wang ./target/debug/wang.exe -BodyReplay enabled
```

Both commands use the same CLI and unchanged `m50-semantic-v1` fixture.
We ran disabled, enabled, enabled, disabled. Each run used three separate
warmups and 25 measured changes to an actually executed leaf function.
Every edit still triggered one build check, the same 50 syntax hits and
one miss, and the same value as a fresh process. The invalid-return and
mtime controls also agreed, and all watchers exited normally. The [full
paired traces](watch-scalar-body-windows-samples.json) retain every sample.

| Run order | Body checks / replays on every measured edit | Body phase p50 / p95 |
|---|---:|---:|
| Disabled | 501 / 0 | 16.950 / 26.460 ms |
| Enabled | 109 / 392 | 8.975 / 15.710 ms |
| Enabled | 109 / 392 | 11.251 / 17.993 ms |
| Disabled | 501 / 0 | 17.076 / 27.445 ms |

These are scoped body-phase observations from one local generated fixture,
not publication latency. External publication wall times came from
uncontrolled scheduling and are not used to establish a speedup. This is
not validated general module invalidation, another target, or completion
of the plan's p95 gate.
