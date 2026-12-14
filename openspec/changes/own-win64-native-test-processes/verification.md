# Win64 native test process ownership: focused evidence

Foshan, Windows x64 MSVC, 2026-12-15. Isolated base
`98d419f3d678a7f7a28db9190d688d240457895a`. No runtime source, public ABI or tracked
COFF edits. A fresh private Cargo target used locked offline dependencies, two build
jobs, debug info off and neither experimental typed async nor VM root quiescence.
All counts below are revision-specific, not cumulative.

## Failure and diagnosis

- `5e6b758b74bbec3765f2a261148e8c5b426aa960`: 3/3 native_test unit checks passed.
  The first integration stopped at 2/4 native_first_failure cases; the new binary
  did not run. A complete, successful partial-print case was treated as a file
  error because the Job still had a member after the image signaled.
- `641960e9da175382180deacefc435b95a5b6a055`: comparing Job IDs with the original
  root ID alone still produced 2/4 in the same group. A finite four-case CLI probe
  printed all expected rows and the primary diagnostic `intentional case failure`
  before the unexpected live-descendant report (CLI exit 1). This was not a
  result-parser failure.

The same 8,704-byte generated console PE, SHA-256
`A3CCACCDCD7B011927EF9183A77AE7F30570ACCFE00CA28578E6CCC342D12DBB`, was launched
twice with redirected handles and separate atomic Jobs. The source contained no
child launch. Both runs exited 1 as expected, reached zero active members, and
produced byte-identical stdout and stderr. Times are observations, not thresholds.

| Flag | Root PID | Observed private Job timeline |
| --- | ---: | --- |
| CREATE_NO_WINDOW | 127596 | At 3.655 ms a second member (76708) was present. At 20.200 ms the root was signaled but 76708 remained. At 22.146 ms active count reached zero. |
| DETACHED_PROCESS | 80200 | Only the root was observed. At 7.963 ms it was signaled and active count was zero. |

This is consistent with a hidden console host, not an identification of that member.
The fix avoids creating a console rather than adding a name exception or a grace
period for live descendants. The independent control used file handles. The CLI
tests below exercised the actual pipes.

## Passing candidate

`8a2eb242275b2610438f3d1f256aee7a5004fd07` changed the launch flag while keeping
the suspended start, atomic Job and handle list. Only windows_job.rs changed after
the initial unit run. Commands are in [tasks.md](tasks.md).

- native_first_failure: 4 passed, 0 failed (0.71 s), including initializer recovery,
  first synchronous cause, partial output and standalone behavior.
- native_process_owner: 4 passed, 0 failed (2.01 s); 3 ignored functions were
  nonce-gated helper entry points, not ordinary suite executions.
- Normal CLI: no execution budget, absolute candidate `wang version` via os.exec,
  exit 0. Each stream's 131,328-byte payload was checked, including an unfinished
  stdout line before the result frame.
- Timed CLI: two selected files, two workers. The first case's `primary diagnostic`
  occurred once, first on stderr, before the 1,500 ms timeout. CLI exit 1; no
  forbidden tail. The completed file alone supplied 1 pass, 0 failures; the
  interrupted file supplied one file error. A same-image sibling in a separate Job
  received its independent release and finished successfully.
- The timed child (79444) and the inherited-writer control (108224) each produced
  the expected nonce and released an exclusive file lease before the six-second
  natural fallback. The latter root exited 0 but the live descendant still caused
  a supervision error. Invalid and non-execution timeout options were rejected.

The separate PowerShell Job wrapper required suspended enrollment before resume.
No outer watchdog fired. Active counts before cleanup and after cleanup were 0 for
every row. Process IDs below are historical observations, not cleanup instructions.

| Stage | PID | Exit | Elapsed ms |
| --- | ---: | ---: | ---: |
| Unit, 5e6b758 | 90596 | 0 | 86449 |
| First integration, 5e6b758 | 104412 | 101 | 4637 |
| Second integration, 641960e | 34884 | 101 | 4616 |
| Four-case probe, 641960e | 65936 | 1 | 131 |
| Passing integration, 8a2eb24 | 112196 | 0 | 6812 |
| OpenSpec strict, 8a2eb24 | 17704 | 0 | 546 |

### SHA-256

| Artifact | Digest |
| --- | --- |
| debug/wang.exe | `141377185BDE008133C7BC79DAC8CFB88EB133962FA32C8B6D044CF70034002B` |
| native_process_owner | `C8B0267599BCF51A460202B6F6185B1A4891BFBEF80414CBFB53583F212D363F` |
| native_first_failure | `B08F10375AC67582FC1C0E5FACBEFC6388332B08CF3E5EB22CF3C1D27006801E` |
| runtime-fs | `F51732D47CA7D53FCC584E500364B8049931C892CD5B46E86C876E6AEDEE5558` |
| runtime-types | `CBE63E0871B3F679118E2F2568AFFB3EFCEB957310DCC86BB15192235BFEE8A3` |
| runtime-sync | `301EB136F0749A69A6C3CFF54936D096F9B6BCDBA1CE83AB3682BBF12CEE3154` |
| runtime-log | `C75AD5D175C907E88EE5987BEBF832E4CF3AE577FFAACD409F43D753CFFD741F` |

All four runtime inputs remained unchanged. Final generated per-file test images
were disposable and were not individually hashed. The flag-control PE above is
not one of those final images.

## W32 integrated check with the W31 runtime

Applied the four isolated changes to W31 `7f3fc6bd3cbd6b42f9722c4de6dd1a6b25198d63`.
The 14 changed files matched the isolated T01 tree. The integration candidate below
did not change AOT code, test frames, first-error handling inside the runtime, or
task draining. Its runtime objects were **not** the older isolated inputs above.
The [W31 object build](../verify-text-byte-ingress/verification.md) supplied the
matching four-object set, including the FS/types hex decoder split.

On Foshan at `66d9cf026060f726f73bee2748717f4c8c833fad`, a single command in a
fresh private target built and exercised the actual CLI. Both debug profiles used
debug level 0; no experimental runtime, typed-async or host-compiler override was
set. No installation or separate CLI build was used.

```pwsh
cargo test --locked --offline -j2 -p wang-cli --test native_process_owner -- --exact native_timeout_only_reaps_its_own_tree_preserving_first_failure supervised_cli_preserves_both_streams_and_a_real_child_without_a_budget --test-threads=1 --nocapture
```

Both named tests passed in 1.72 s (0 failed, 0 ignored, 5 filtered). The independent
outer Job enrolled the suspended Cargo process (PID 119552) before resume. Exit 0 in
89,155 ms including compilation, well inside 360,000 ms; the watchdog did not fire.
The active count was zero before disposal and zero at final verification.

- No test-image budget: the generated program ran the absolute candidate CLI with
  `version` through os.exec, and the test checked 131,328 payload bytes per stream,
  the unfinished user line, the result row and exit 0.
- 1,500 ms per generated file, two concurrent file slots: the CLI exited 1 and the
  unique first diagnostic preceded the timeout. The timed file did not run its
  tail and contributed a file error, not partial case counts. The healthy file
  passed and the separate same-image sibling completed after explicit release.
  Child 121184 had the expected nonce; the exclusive lease was available again
  before the six-second natural exit marker.

The harness dependency record resolved `CARGO_BIN_EXE_wang` to
`<private-target>/debug/wang.exe`. The generated manifest contained exactly the
four expected objects, and their raw hashes matched before and after. The
per-file generated test programs were disposable. All hashes are SHA-256:

| W32 artifact | Digest |
| --- | --- |
| debug/wang.exe | `4034B6D4D7FA29B062B251AD62063B324E6542EAD50F811ED480B9FF180984E4` |
| native_process_owner-a2296b7b57311790.exe | `4373CFD23049A5C2DB0EF05E238FBFA70E875729325C2ACF942726F7A6D7B26D` |
| native_process_owner-a2296b7b57311790.d | `740EFB9566885EB531F2D63401F12DE345C75E8CA31EA8679F384B4C75E961D8` |
| wang_aot_assets.rs | `F2CCFF9EC2E9AC1B83A131BC91E5454E1C52B352C06E7E2AF329C800D4623F01` |
| runtime-fs | `F3D59F2D4D0A6275D6109FEE8AB6451D24BE0F197E09AE9FD5F7A8EEF9A27DF6` |
| runtime-types | `3D5FBC6E75139055ACC7EEB48E9288A358F0799361F6CFAD1BBADF1733FF03C1` |
| runtime-sync | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| runtime-log | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |

The earlier unit and 4+4 integration groups were not rerun or counted here.
No full regression or cross-platform tests ran. Job ownership is not a default
wall-clock limit, a guarantee about unrelated processes or arbitrary descendants,
a trusted per-case receipt, or a proof of task-memory retirement.
