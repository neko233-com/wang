## Static checks

From the root use `pwsh -NoProfile -File ./openspec/changes/check-unit-scoped-deadline/verify-source.ps1`. Compare the original worker control with the 1662-byte LF companion, changing only one legacy launch and one nominal wait projection. In the private joint assembly use `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_local_deadline_` and focused backend controls. Exercise renamed bindings, a shifted source, forged service identity, capture reorder, report aliasing, missing or duplicate sends and stale source/IR. Verify the same typed source is rejected without the experimental capability.

## Real gated execution

Use a fresh directory per run with neither barrier present. Bound, wait for and reap each owned child, never kill by image name. Apply the marker ordering of `scripts/verify-windows-local-deadline-resume.ps1` separately to source, cold package without source and the self-linked Windows PE:

1. Observe `timer baseline` and record stable thread IDs before releasing `start-produced-deadline`.
2. Require exactly `deadline prologue` and `scope waiting` in either order. Do not release cancellation after only the first line. Confirm no extra parked thread on the PE, comparing the existing reactor baseline.
3. Release `cancel-produced-deadline` and require `scope cancelled and drained`, zero exit, no extra output and empty stderr. Bound the entire exchange well below the 60000 ms timer.
4. In the VM separately force the root error path and prove an unrelated third timer survives. The main oracle specifically requires the independent service's own Cancel after the child and parent finish. A process exit is not that error-path proof.

## Combined Windows evidence (E3 only)

Private Foshan x64 MSVC integration: tested source `07fd51270d7c02da4b77242800f91af4525cf1a1` plus its newly generated freestanding COFF `3796256BB24E28FF51D5AA2F17052441CC1B032FE0C6B8D421B4D7A2B38EDB1C`; opt-in CLI `C712DE1F12B7E1627F728F0CB4CC4AAB4F8C5EBE5025ECBC06CF221E44016E02`. Only compilation set `WANG_P01_TYPED_ASYNC=1`. All CLI and executable runs had both that variable and `WANG_AOT_CC` unset. Artifact digests below are SHA-256; input and output text use LF including final newline.

All 14 focused Rust tests passed on the first run, offline and locked with two build jobs. The `unit_local_deadline_` filter above covered four library and six checked_unit_await tests. Both Win64 lowering tests passed under `typed_local_deadline::`. In the core library, both ignored exact cases passed with `--test-threads=1`:

- `scheduler::resume_tests::typed_graph::p01_unit_graph_local_deadline_signals_are_bound_to_real_activations`
- `scheduler::resume_tests::typed_graph::p01_unit_graph_scoped_deadline_owns_only_its_reported_activation`

A single-worker FIFO barrier observed the real callback's return, its activation and the owned timer. The harness tried normal parent cancellation, a replayed report causing root Result cleanup, a cancelled parent before publication, failed frame admission, loss of the PC0 grant, and two real Cancelled deliveries to PC1 (one with its own grant removed). The test-only ID observation came from that same frame's deadline producer, not a registry search or a synthetic terminal value. The Result case evaluated the original receive expression again and ran the same main-exit cleanup helper; it was not a replacement CLI program. An unrelated third timer stayed live until independently cancelled. The service outlived ordinary scope cancellation. Missing publication closed only the report; failed admission published the true Failed observer. Final probes required no pending work, live links, parked frames, extra owner references or effects. VM Result cleanup is not a claim about native fatal process termination.

### Real gates

For each invocation use a separate empty working directory without gate files. Run `wang run local_deadline_workers.wang`; use `wang build local_deadline_workers.wang --out pe --no-plugins` and `wang build-lib local_deadline_workers.wang --out cold/local_deadline_workers.wanglib`. Remove the isolated source, confirm no loose Wang source is present, then run its PE and `wang run local_deadline_workers.wanglib`. The self-linked PE reported x86_64-pc-windows-msvc, bin-aot, no plugins and zero appended bytes.

Require `timer baseline`, then release the first file gate. Require one `deadline prologue` (P) and one `scope waiting` (W) in either order. Before releasing the second gate require the PE thread ID set to match the initial set in two consecutive samples, not merely the same count. Require exactly `scope cancelled and drained` at exit. All paths exited 0, no other output or diagnostics except one cold installation notice. The 60000 ms delays were not shortened. Thread snapshots do not imply no transient threads.

| Path | Baseline → parked | Middle order | LF stdout SHA-256 |
| --- | --- | --- | --- |
| Source VM | 21 → 21 | W P | `29B2D6FFFB3EA8C4B0B604EAE51CB17AB88EE9E30A71B89C32E9CCD3D4790169` |
| Cold VM | 21 → 21 | W P | `29B2D6FFFB3EA8C4B0B604EAE51CB17AB88EE9E30A71B89C32E9CCD3D4790169` |
| Self-linked PE | 2 → 2 | P W | `B1F7CB82B1D824EB6761D21E61F86817ED75EC21EB8DEF6B928D7ED9CAE5780E` |
| Original W28 VM | 21 → 21 | W P | `29B2D6FFFB3EA8C4B0B604EAE51CB17AB88EE9E30A71B89C32E9CCD3D4790169` |

All four paths returned to their own original thread ID set. The observed PE pair was 30168 and 86768. Its middle order differed as explicitly allowed by the original control; no output was sorted for hashing.

- Frozen LF source: `D7D1ACF6B250214454F2ED3739707BC1C985E540D74CD37D820832887E436D54`
- ABI 3 package: `09393CD1A5E2B1884402D6BBEA80EA69198528F92F84F593E0D6F8F7F62F3122`
- Win64 PE: `C719B50CE25617E3709EFC5F64268418E84AB2B6969B3B8660FA2CF3E0595CD1`

The previous E2 enabled reader `E59064C9AF51176C6B90D1F075F107961375876617A7EECB7DD6283DF45201FE` rejected the archive at checked reproof (`E_ASYNC_UNPROVEN` at 4:31). The W28 default reader `37891B5767C59772F52B40C3C5AB7148EAFE8330DF018CA25843023FFE95455F` rejected ABI 3 before reproof (expected 2), and rejected the converted source in `check` (unknown `TaskOutcome` at 6:9). All three negative checks exited 1 with no standard output and no installation. W28 also ran the original LF-normalized fixture `F40EDA2B3002498BBE2972217BA190DEFC1BDB30F7DCBD4230726FFDBCD665EE` using the same gates. Historical controls are not a same-source default build.

### Inventory boundary

The migration inventory is 27 resumable fixtures plus `task_after_ms` and `task_after_ms_dynamic`. This is the last missing direct companion (29/29 sources; four extra scope slices do not count). The original controls have 57 legacy launch calls and 109 await sites. Their companions have no legacy launches and 108 nominal await projections. The one deliberate difference is the synchronous ancestor Join from C3 instead of attempting a cyclic await. This is private inventory coverage, not a combined rerun, a public cutover or general async support.

All validation subprocesses used private kill-on-close Jobs assigned before resume. Time limits: 150 s Cargo, 90 s COFF, 35 s native build, 15 s for each entire gated run or ordinary CLI, 5 s stream drain. Each exited with zero active descendants. No full suite, production release or other platform is claimed.
