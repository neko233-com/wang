## Focused checks

From the repository root run `pwsh -NoProfile -File ./openspec/changes/check-unit-external-timer/verify-source.ps1`. This compares the conversion to the two unmodified CLI controls; it does not execute them. Use `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_external_timer_` in the coordinated Windows build. The enabled build must reprove a single PC, targets 0x10000, no outgoing edge or spill, and 3 + 1 distinct root receipts. Recheck default-off rejection and the distinct nested and eight-PC single-capture controls separately.

## Whole-source oracle

Use a bounded process per VM, source-absent cold package and matching native executable. The invalid delays are runtime results, not compile-time failures. Require a clean exit and no unowned workers. Time out and reap only the owned process on failure. The listed values are expectations, not a run receipt.

`task_after_ms` expected lines:

```
zero ready
deadline ready
deadline cancelled
scope drained
main released final handle
deadline ready
```

`task_after_ms_dynamic` expected lines:

```
40
0
-1
resumable received range rejection
60001
ordinary worker continued
-2147483648
60000
dynamic deadlines drained
```

## Combined Windows evidence (E1 only)

Foshan x64 MSVC. Tested tree `967d3dadb7db875a6eb55ab554a33d8751891cda` plus its regenerated private freestanding COFF `D175D50C6A80ACD7320FF05A9C839A7DE540E61B5FB8BB2FB68D9EADE5089845` (SHA-256). Enabled CLI `76EBEBDF32DD66F930BFE06D6F32A9BAE15F50FACB7C9251A8D01F82A12BFC9B`. Compilation alone set `WANG_P01_TYPED_ASYNC=1`; all CLI runs had it and `WANG_AOT_CC` unset. No public flag, hosted fallback, new timer service or new archive field.

The first checker group had one failed test: the multiline negative edit did not match a CRLF checkout and its nonempty-change assertion stopped the test. The corrected test normalizes that input to LF without weakening the rejection assertion. Final focused groups: `unit_external_timer_` 6/6 (core lib and checked_unit_await), `p01_unit_graph_timer_` 2/2 (core lib, ignored filter), `typed_timer::external_timer_authority_is_bound_to_the_exact_statement` 1/1 (AOT lib, ignored exact). VM probes distinguish cancellation before/after registration from cancelling only the observer; root Result-error and project replacement revoke only the outstanding unclaimed timer. An unrelated live timer remains independently cancellable. Range rejection used no reactor, and the ordinary owning task inherited failure, not its child's code.

Run the converted LF source as `wang run <stem>.wang`, then `wang build <stem>.wang --out pe --no-plugins` and `wang build-lib <stem>.wang --out cold/<stem>.wanglib`. Remove loose sources from this isolated runtime tree. Run its emitted PE and `wang run <stem>.wanglib` from cold. Both controls matched the complete line oracles above in all three modes (six zero exits; stderr empty except one cold installation line). Both images were self-linked x86_64-pc-windows-msvc bin-aot PE with plugins off and zero appended bytes. SHA-256 digests, stdout normalized to LF including the final newline:

| Stem | Source | ABI 3 package | VM = cold = PE stdout |
| --- | --- | --- | --- |
| task_after_ms | 6A7058E2549BEC7346E2403C88654E46E72DC67E9294A6AC9B303F3A84B1B943 | B5203618ED6A57B19026EB3C7610BDA667ED1F08EB18F32865209DB2B5A1F6F5 | 8B94B71D535BE6B8F949D4A76CAB12EF85E883FB8C36E00904FB0C9D9A0BF35D |
| task_after_ms_dynamic | F1C1345EB45457B828F57D3086D655757B5AE595B7EA1791D1A781C1BD3E8F5C | 205D6004AB18D778D89086933BCE84558F135596C85F7039B64C86140CACE1DB | B7A3892AE4425AE24069B62B62954A6279C9B415ECCFD2D8BC8DDDFE6DDEFCDB |

The prior D5c2 opt-in reader `4F694F57D0D5CC2733E89E7A4FE6D39839769D63731BE624753A9DB227C24206` accepted the ABI, then rejected both during checked reproof (`E_ASYNC_UNPROVEN`, line 10), before installation. The fixed W28 reader `37891B5767C59772F52B40C3C5AB7148EAFE8330DF018CA25843023FFE95455F` rejected the ABI 3 header (expected 2) and separately rejected both companion sources in `check` (unknown TaskOutcome). All six negatives exited 1, empty stdout, no installation. This is a historical disabled control, not a same-source flag-off rebuild.

Every build and execution used a private kill-on-close job, assigned before resume. Per-command limits: 150 s for Cargo, 90 s for COFF, 35 s for PE build and 15 s for CLI/PE execution, with a 5 s stream bound. Each job reported confirmed process exit and zero active descendants. No full-suite, release, cross-platform or locally-produced deadline result is claimed.
