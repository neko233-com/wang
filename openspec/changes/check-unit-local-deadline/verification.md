## Focused checks

From the repository root run `pwsh -NoProfile -File ./openspec/changes/check-unit-local-deadline/verify-source.ps1`. This verifies the exact conversion without executing Wang. Use `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_local_deadline_` in the coordinated Windows assembly. Check disabled rejection separately. The source requires one owned producer, no captured Task, one terminal PC, no spill and three disjoint direct starts over the same channel and Arc.

## Acceptance oracle

Bound each process, wait for exit and reap only the owned process on failure. Compare actual source VM, cold package without source and matching native PE; require success, restored Arc count, exact 233/233/-1 observations and no leftover workers. The expected stdout is not a test receipt:

```
wave prologue
frame activated
wave prologue
cooldown expired
wave prologue
invalid cooldown stayed failed
```

Inject a separate failed admission with no signal in the private protocol. It must not consume any prior receipt, block indefinitely or masquerade as a real failed timer. Preserve ordinary blocking Receive, the legacy local deadline path and the external-timer controls.

## Combined Windows evidence (E2 only)

Private Foshan x64 MSVC integration. Tested source `d41c6d847727f50523d2effcf47c1736457c8774` plus its regenerated freestanding COFF `8085B6A20D711D031B266A8DE6B762E5624A7BD6854DC40D7B3389CFD0DBB2E0`; opt-in CLI `E59064C9AF51176C6B90D1F075F107961375876617A7EECB7DD6283DF45201FE`. SHA-256 digests below use original artifact bytes and LF-normalized source/stdout including the final newline. Only compilation set `WANG_P01_TYPED_ASYNC=1`. Execution had both that variable and `WANG_AOT_CC` unset.

All seven focused Rust tests passed on the first run with `--offline --locked -j 2`. Run the checker command above (2 lib + 3 checked_unit_await), then the two exact filters with `cargo test --offline --locked -j 2 -p <crate> --lib <filter> -- --ignored --exact --test-threads=1`:

- wang-core: `scheduler::resume_tests::typed_graph::p01_unit_graph_local_deadline_signals_are_bound_to_real_activations`
- wang-aot: `typed_local_deadline::produced_unit_deadline_requires_its_prologue_and_joined_receipt`

The fixed three starts each issued one real owned deadline at PC0; the VM continued at PC1 with the delivered terminal outcome and never treated the delay scalar as a Task. The single-worker queue test separately checked cancellation before PC0 and after a terminal delivery was queued, plus real frame-capacity failure on the third activation. The certified receive rejected absence in all three cases; only the real range-failed child produced the worker's -1 signal. It also rejected reordered starts and receipts, a different channel, and a different same-valued owner. Each mode checked retained payload count restoration, scheduler retirement and empty queue. No ordinary Channel API or global deadline behavior changed.

Run the frozen LF source with `wang run local_deadline.wang`, then `wang build local_deadline.wang --out pe --no-plugins` and `wang build-lib local_deadline.wang --out cold/local_deadline.wanglib`. Move the temporary source outside the isolated tree, confirm no loose Wang file remains, execute the self-linked Win64 PE and `wang run local_deadline.wanglib`. All three paths exited 0 with the same six lines (no diagnostic except one cold install notice). Retention reported bin-aot, x86_64-pc-windows-msvc, PE, no plugins or appended bytes.

```text
wave prologue
frame activated
wave prologue
cooldown expired
wave prologue
invalid cooldown stayed failed
```

- Source: `3AB2184FE961EA9A9C1507BB6EB863457D5EF4DB890561A55C6CB3ABC64E6302`
- ABI 3 package: `5C4C3D180BD1C2097C106A286CD4E9473A4B7923C66882B4DBA685C2EA8A19DE`
- Win64 PE: `FFBC0E2FE51ADC174734C32F45EAB005B44C30DF98969857D0EFBA8F69D2253A`
- VM = cold = PE stdout: `2D13918DBE44C11FFC173C509CF33F9E8A873B96F719C4B31DA8B40A9B5CBE83`

The prior E1 opt-in reader `76EBEBDF32DD66F930BFE06D6F32A9BAE15F50FACB7C9251A8D01F82A12BFC9B` accepted the ABI but rejected this package during reproof (`E_ASYNC_UNPROVEN` at 4:31, before installation). The fixed W28 default reader `37891B5767C59772F52B40C3C5AB7148EAFE8330DF018CA25843023FFE95455F` rejected ABI 3 before reproof (expected 2) and separately rejected the companion source in `check` (unknown `TaskOutcome` at 6:9). All three negatives exited 1 with empty stdout and no install. This is a historical default control, not a same-source flag-off build.

Two independent VM-only controls exited 0. W28 ran the original unchanged local-deadline program (source `99638398C9AE168A4BCD1BBF629AAC3CA69A20118819723545A7B17C616AC544`) with the same stdout as E2. The E2 CLI ran the unchanged E1 external-timer companion (source `6A7058E2549BEC7346E2403C88654E46E72DC67E9294A6AC9B303F3A84B1B943`) and matched E1 stdout `8B94B71D535BE6B8F949D4A76CAB12EF85E883FB8C36E00904FB0C9D9A0BF35D`.

Commands used private kill-on-close Jobs assigned before resume, with per-command deadlines (150 s Cargo, 90 s COFF, 35 s native build, 15 s execution, 5 s stream drain). Confirmed process exits and no active descendants. No full suite, production release, other platform or scoped local-deadline result is claimed.
