# Verified in-memory sessions: Windows x64 focused receipt

Source under test `4701530b5f60130a8f8eebf20644878a1eb4e3d4`, tree
`e73ea3d8407d224726ff09cc3512d56163e30175`. Production code is unchanged
from `8525078bcd48d6d3b9aa7f94a684d0e7348ddfb1`, based on
`a9291689f51d8633a65e311bc1ef8e5bea9cd266`.

## Scope and results

```pwsh
cargo test --locked --offline -j 2 -p wang-core --lib interp::verified::tests:: --message-format=json-render-diagnostics -- --test-threads=1
openspec validate verify-memory-hot-sessions --strict
openspec validate hot-reload-modules --type spec --strict
```

The first attempt on `8525078b` stopped at compile time with E0616:
tests.rs:217 attempted to read the private snapshot revision twice. No
test ran. The only correction was to compare the revisions of the two
freshly prepared offers instead. No visibility, policy, production code
or existing stale/foreign witness was changed.

The first completed test run passed 5/5, 139 filtered out, 0.02 s.
Three existing dead-code warnings came from reflection.rs:41,57,162.
Both scoped OpenSpec checks passed with empty stderr.

- `interp::verified::tests::binds_the_checked_declaration_and_migrates_the_latest_value_after_reorder`: the existing test.app/1.0.0, src/main.wang entrypoint wsym1 vector selected the checked service despite a display rename. Import reorder moved the marked worker from module 1 to 2. Calling the old service after preparing its replacement yielded 12; the committed service returned 22 using the latest counter, then direct worker dispatch returned 31. The old weak program witness expired.
- `interp::verified::tests::equal_bytes_do_not_authorize_a_foreign_or_superseded_offer`: equal revisions and sequence numbers did not authorize foreign or stale proposals. A pending proposal held neither the base program nor the host alive, and the other original owner still returned 11.
- `interp::verified::tests::rejects_contract_and_authority_changes_without_publishing_or_resetting_state`: manifest identity, effective policy, export, hot slot and active initializer refusals left the prior generation usable. The counter progressed from 11 to 12, then 15 after a compatible retry. A proposed initializer containing output was never executed.
- `interp::verified::tests::scalar_channels_do_not_coerce_argument_width_or_use_display_names`: short names, wrong arity, signedness and width were refused before invocation. Int8, bool, uint64, float32 and a string containing NUL were round-tripped by committed functions.
- `interp::verified::tests::sealed_input_requires_one_canonical_reachable_file_graph`: virtual paths, finite file counts, duplicate or unreachable input, package and missing targets, duplicate aliases, hooks, profiles, dependencies and repeated symbol tags were checked without calling rejected code. Reordering the supplied file vector left the revision unchanged.

This proves a serial, opt-in core VM path for caller-trusted scalar service
snapshots. It is not a test of filesystem acquisition, Git provenance, an
archive, CLI or DLL, concurrent cutover, interrupted calls, sandboxing,
arbitrary initializer rollback, or a native application. The on-disk
symbol query was not rerun: the existing wsym1 golden is pinned directly
in the test. The file-count refusal does not measure the 16 MiB limit.

## Process evidence

On 2026-12-15 UTC, the Windows MSVC Cargo invocations used a private
target, no Wang environment overrides, test/dev debug zero and one other
Cargo root observed at each admission. The corrected attempt reused
the first attempt's dependencies, not an old test executable. Each Job
enrolled before execution and recorded the root exit, both EOFs and zero
active members naturally, without forced cleanup:

| Job | PID | Exit | Active at root → final | Time / bound (ms) |
| --- | ---: | ---: | ---: | ---: |
| Initial compile | 83340 | 101 | 0 → 0 | 57859 / 300000 |
| Corrected test | 107516 | 0 | 0 → 0 | 29778 / 300000 |
| Change | 27624 | 0 | 0 → 0 | 762 / 20000 |
| Canonical spec | 30052 | 0 | 1 → 0 | 662 / 20000 |

The transient member in the last Job was not identified. The PE is a
Rust library test image. Retained SHA-256 receipts:

```text
232A4774CD3DCA04AE27569D4F07037AC56EB3AFCE73698D239709BFEA38482D  initial/focused.out
899E666251E4D5EF6E41923ED5A9A5122C5848D33CBA3BB2F839CF8304B8D946  initial/focused.err
772CFDA19E4221D82B1969D4B26623493DC1CA43BA1CBF938045A1A03F1493DD  initial/focused.job.json
FD79CD318B3E80A274896851F9F114DCC8783730D7089D4BD59C14E809520E6D  inputs.json
3647A6F3EF55260E95A179E75150A7EFDD3FC533E510C953EB6A639016B48A26  compiler-artifact.json
10E7F997E2BF6EEBE3264CE09D700F8A26CEF8A15E564ABFDD6A6B035BC3C599  artifact.json
0CFB4FAEDF50E02B0FB47937A44446B1F766B077BC089A9FDE6C39E5B5376077  wang_core-2f0902cb067af24b.exe
88FCBC6CC28444B5032ADCE0F95C53D983F14B248344C5F4DB83B2DD252CCE5B  wang_core-2f0902cb067af24b.d
9363A3B2DB5E8DE976ECB6FDB0C68F5F8A0FA4239CA1EFE9AF397B4796A00E6B  focused.out
6A875854CDED8F115222642F1A144F105487678BA9FA53F8414DDC6F67BC8142  focused.err
28352E9494AC51FFA158F14BDA1458B0103D023B5EB6C54E181CB4DEFC79353C  focused.job.json
CB0748BAF805EDE1068876B4588B2CEE46BCC1AEF1697E9677933422B75A91C6  change.out
35EE0ED93AF57A402161290FD61692782CF19268283111B709680BCE2A4CDA03  change.job.json
F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB  spec.out
DE2FA69E8C68E24A950C5739177F00DF6C3D686C2EA4BD2F27C4EE030E6CAAF7  spec.job.json
```
