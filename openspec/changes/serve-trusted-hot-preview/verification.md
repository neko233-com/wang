# Trusted scalar preview worker: Windows x64 receipt

Measured source: `dd9ab5c51c3ecba12595aedafb73c23c7d5a69c5`; tree:
`47fba27a94b486774d28b1bfd0933fbeede17f82`. The shared producer ran only
`cargo test --locked --offline -j2 -p wang-cli --test hot_session --message-format=json-render-diagnostics -- --test-threads=1`.
That one invocation passed 5/5, zero filtered, and produced the plain
Wang CLI used below. No separate CLI build or test rerun was needed.

## Focused in-process checks

- `checks_publishes_and_calls_the_same_symbol_with_latest_live_state`: renamed entry, reversed imports, stable service set, current-state transfer, compatible commit, incompatible candidate, discard and typed bool/void results.
- `only_exact_checked_scalar_channels_reach_calls`: exact signed 64-bit decimal extremes, wrong scalar representation and width, unopened/duplicate opens, no display-name dispatch.
- `closed_checked_graph_rejects_capability_spawn_dynamic_method_and_virtual_escape`: an uncalled capability, nested Spawn, method dispatch and a noncanonical virtual path reject without running the proposed code.
- `malformed_or_oversized_frames_stop_before_any_following_frame`: wrong version, duplicate and unknown fields, mis-shapen payload, incomplete input, exact line bound and over-bound stop.
- `refuses_one_extra_frame_without_dispatching_it`: the 129th request cannot dispatch; exactly one limit refusal follows the first 128 replies.

These use the same production request handling and VM in-process. Their
test image is not the proof of executable stdio behavior.

## Live executable, one supervised child

A separate Windows x64 CLI process ran `wang hot-session --trusted-stdio`.
The private parent sent each of 11 complete frames only after checking
the preceding reply. It supplied exactly the tracked, finite scoring
snapshots as virtual files and recomputed each revision from those bytes.
The old service returned 11; prepare emitted only ticket 1; another
old call returned 16. A wrong ticket was refused. After commit, the same
sorted stable symbol set returned 26 under generation 2, reading the
latest old score. Wrong width and a consumed ticket were rejected without
an application value; the next valid call returned 28. Finally the
parent prepared ticket 2 without committing it, closed stdin without a
quit request and observed natural exit, both EOFs, no additional stdout,
and empty stderr. The isolated working, home and temp directories
remained empty.

| Job | PID | Exit | Active after root → final | Ownership |
| --- | ---: | ---: | ---: | --- |
| Shared scoped Cargo producer | 25372 | 0 | 0 → 0 | BeforeExecution, both EOFs, natural |
| Live preview CLI (15 s cap) | 75160 | 0 | 0 → 0 | BeforeExecution, both EOFs, natural, exact root gone |
| Change strict | 92044 | 0 | 0 → 0 | BeforeExecution, both EOFs, natural |
| Canonical spec strict | 82212 | 0 | 0 → 0 | BeforeExecution, both EOFs, natural |

The two offline strict validations were only
`serve-trusted-hot-preview` and `hot-reload-modules --type spec`.
Both passed with empty stderr. The CLI's depfile is its actual compiled
unit's output, not the stale/incomplete top-level aggregate. The nominal
test-unit and core depfiles were independently retained.

This receipt covers the explicit serial trusted pipe workflow, not
simultaneously live frames, general resource confinement, author
authentication, path or archive acquisition, a native hot replacement,
or another platform. The supervisor proves its own fixture's termination,
not that arbitrary user code can always be interrupted or will terminate.
Retirement of a weak prior program is the separate verified session test,
not something inferable from this process's stdout.

## SHA-256 evidence

```text
D29328E7BC8FDAF159BF8B510929058E4AE8E2D6F7209E5160239B5AB24A6EB8  producer receipt.partial.json
C3087563AA2EABF4AC6133E55932B111A94DC416A742D29515AA5CF69DA24EFE  producer artifacts.json
37450641A5B61E94E610EC70C2CF7AEE100592CAE5D1D1413C895608ADD57945  test-outcomes.json
F36C0E0C160204D3E15315BFD8D330EC82337A264CB5F8BC0F89E364D3C2B01C  hot_session.exe
8A2F84415CCFCFBE066B6ABD6A1DD66EC607D14ED68174CCB07AC88F58285F40  hot_session.d
1CA12B11B49A6FE3B3638B974903206A3A4A38A5AC86D25A8CB6F4EFD5167E32  wang.exe
ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2  wang_cli.d
7E577FB480DD6C8D87485A63453EFB37C755E887672C80C324B1F5713A2D196B  wang_core.d
21847964411295CF0AF30D046A367158F6E85A6C2772C168DD78C669C40B1573  interactive-v2.ps1
F62B075377631B72F468F2B08070158DC5B7A40FD29BEA31B3A001362A495BEE  interactive.job.json and 11 frame hashes
9B77D96395BCC68C8E9C85DE7D1EBEC0506C63355E54DE9A9F0B8F642E85639F  stdout.raw
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  stderr.raw and both strict stderr files
C8B2A42C81051B246DA9C4AED991C229E41BD050BF1CDE2AC3B7A6F6A29BBF42  change.job.json
5D96E147E9B788CB52765556013E6F662828C01D612D8E0CA295CEC914BAC384  spec.job.json
```
