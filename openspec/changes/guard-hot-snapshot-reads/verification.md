# Fallible retained snapshot reads: Windows focused receipt

Measured source `d7574a5926dd5e4548725ba9c7cb5dd60f2b40b8`, tree
`e6851a4499d0a81c7032b743f3b8f6216e7a9dc4`, parent
`e9032dd61b55053d8009dc1cf3d7f543191a866b`. Local Windows x64 MSVC,
2026-12-15 UTC, fresh private target. No Wang opt-ins, dev/test debug 0.

## Scope

```pwsh
cargo test --locked --offline -j 2 -p wang-core --lib interp::hot_snapshot::tests:: --message-format=json-render-diagnostics -- --test-threads=1
openspec validate guard-hot-snapshot-reads --strict
openspec validate hot-reload-modules --type spec --strict
```

One focused run: 4 passed, 0 failed or ignored, 132 filtered out, 0.01 s
test time. The compiler emitted three unused-code warnings in unchanged
`reflection.rs` (39, 55, 160). Both local OpenSpec strict checks passed.

- `interp::hot_snapshot::tests::snapshot_reader_returns_a_path_and_can_retry`:
  isolated reader reports the nested path and retry guidance, then permits
  shared reads after release.
- `interp::hot_snapshot::tests::mismatch_label_is_independent_of_snapshot_access`:
  isolated diagnostic helper labels a busy object without needing its
  interior, then returns the concrete name when available.
- `interp::hot_snapshot::tests::class_bytes_and_json_migrate_past_shared_readers`:
  ordinary preserving VM load commits once. The new alias and owner share a
  detached object; the new code prints 4, 120, 41 on separate lines. Old
  readers still see 3, `abc`, 7.
- `interp::hot_snapshot::tests::collection_readers_keep_old_contents_while_new_views_see_writes`:
  ordinary preserving VM load commits once. New list/view, set, map,
  array and queue operations print 1, 1, 8, 8 on separate lines. Old
  readers retain the original array value and empty collections.

Only the two isolated helpers used exclusive borrows. Both VM cases were
healthy replacements with **shared** readers. No busy/unsupported
end-to-end VM scenario, old implementation, CLI, watcher, external
consumer, native application, cross-platform run or full regression was
executed. The conversion-to-preflight diagnostic path was reviewed in
source, not claimed as an observed busy VM rejection.

## Process and artifact evidence

Before-execution enrollment, root wait, both stream EOFs, exit 0 and
zero active Job members both at root exit and final observation for all
three processes. No forced cleanup. Cargo PID 81160, 05:27:24.1776746Z,
54,490 ms under 300 s, no competing Cargo root at launch. Strict change
PID 83084, 550 ms, and spec PID 90096, 501 ms, each under 20 s with
empty stderr. The PE below is the Rust library **test** executable, not a
Wang AOT image. SHA-256 of the retained receipts and artifacts:

```text
3597BEEB9327093599D7D6B00ADFFABDC4B00DCC37A07AEF0D4188AF4D03F44D  inputs.json
4A81158C758CD62987266F98094F0DF3B554331DCC9638073B44C721A5B71121  compiler-artifact.json
60C4812725981FA58CA68BC7B6A4CCE7632B016F63842F732733C23D6D839C16  artifact.json
75FD3FE2D7DFF74752B5EEA9F02014537FA4EE119DB02B0EEAF5174483E248CB  wang_core-2f0902cb067af24b.exe
5D77282F07C5229231EDF2C3FE3CD4F380FE8999B69F7021A053F5A1F732BCF3  wang_core-2f0902cb067af24b.d
9F526AA433CF18334C4830C3216548C43DD25BA957A814A9A98A07E196378F7E  focused.out
A628DF0508E06153CE023F8AFBCEEC6B8D384C738604E10D5AE81FB66C6DB7AF  focused.err
3EC1ECB86EDCD10D6253E9DF367CB5B725B07F7DD10B2076541763147A192A47  focused.job.json
D96770D5C0404223BF3748268551F4E999A2B83CEAF7E406871160DC8D527371  change.out
F41F9742EC8888BBC72A0B5F3BEE659F5FEBAB5298D17948D3B9346C5D49D359  change.job.json
F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB  spec.out
6DADBB7C41B5DBE8A3C572608FDD81313A132519EF868A3A4F4EFB3EEB4B5480  spec.job.json
```
