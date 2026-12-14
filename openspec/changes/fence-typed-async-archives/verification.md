# Foshan: pre-existing reader, not the new compiler

Windows x64, existing default CLI SHA-256
`18D92CF70A2DDCBF92940DC32CC018C888821906C3DD458AEF23F35E40886836`,
verified before and after. Two isolated invocations of `wang run <file>.wanglib`
used private Windows Jobs with a 15-second per-process deadline. Both direct
processes exited; each Job was checked empty during cleanup.

Each image was the bytes `WANGLIB\x01` followed by UTF-8 JSON. The baseline was:

```json
{"format":"wanglib/1","abi":2,"name":"probe","version":"1","entry":"main.wang","files":[{"name":"main.wang","source":"fn main() { Io.Println(\"abi2\"); }"}]}
```

1. ABI 2 without any additional fields: exit 0, stdout `abi2\n`, stderr
   `[wanglib] installed probe v1 (1 module(s), entry main.wang)`.
2. Set `abi` to 3 and replace the Wang source with the deliberately malformed
   `fn main(`. Exit 1, empty stdout. Apart from the file path the **only**
   diagnostic was:
   ```text
   .wanglib ABI 3 is not supported by this runtime (expected ABI 2); rebuild it with `wang build-lib`
   ```
   There was no source parser diagnostic or installation banner.

These are hand-constructed compatibility probes, not evidence of a typed
producer. The integration group is `cargo test --locked --offline -j 2 -p wang-core --test typed_async_archive`
on each candidate. For the separate Windows execution comparison, use
`crates/wang-core/tests/support/typed_async_archive.wang` (expected stdout
`7\n`), with the original loose source absent for the cold load. No full
suite, other platform or production sign-off is claimed.

## Foshan Windows x64 integrated receipts — private activation only

- Combined source `295dcde3beca7a8524e68ce137c5bc109f97f21c`. The reviewed runtime COFF built with MSVC SHA-256 `666df4c32d607498c63ed7aaab6dc9f905494fa5dca30a5658713b9edaa466f6`.
- With the compile-time guard enabled, targeted checker (4), archive (3) and VM/scheduler (4) tests passed. The same fixture ran as source VM, cold ABI 3 after moving the source away, and actual default self-linked Windows PE: raw normalized stdout `7\n` in all three. A known flag-off CLI rejected the emitted ABI 3 before parsing or installation.
- The same source rebuilt without the guard: scheduler 3 passed and 1 expected guard-only test ignored, archive 3 passed, real generated ABI 2 produced `7\n`, and emitted experimental ABI 3 was rejected. Legacy join/workers still passed on source VM and default Win64 PE; 128 parked frames left actual thread identities unchanged in each mode.
- Additional tests-only SHA `1f1f77d3c6bfe0ce5750865bccbb5d9eb52b79a1` adds and passes three guarded CLI regressions (signed extremes/order, child failure delivery and parent error, explicit hosted refusal) and one AOT proof (reject substituted producer/binding/site). Each owned process was reaped; no new Wang process remained.
- No whole-repository or cross-platform test, public activation, or broad typed-task compatibility is proven. Re-run the retained continuation fixtures against the eventual cutover, and still cover full cross-path cancellation and migration before a default enable decision.

## Phase A: historical reader rejection controls only

These are **not** positive results from a new Unit writer or VM. On Foshan,
use a fresh private directory without any loose source. In a **copy** of
the single-file signed-int32 ABI 3 template from `295dcde`, replace only
the JSON source token of `entry.wang` using System.Text.Json serialization
of the checker's `crates/wang-core/tests/support/typed_unit_race.wang.txt`.
Run each historical reader as `wang run unit.wanglib` on the same bytes.

SHA-256 receipts:

- Template: `C98BF86D6F752F0CCFFED928E62824411F86D49D5962B3444CD9899BD8C1EF41`.
- Unit source file: `48DF4F6EA59264656136B72B2D415376681B3037EBF1E614A49D85DDF00CBB93`.
- Modified copy: `2346595955E98004CDB75FAFA8D8639AD358A8815311BB6279A99046276EEEF6`.
- Default ABI 2 CLI: `6102B538891F7C3567AD0AA2BF75042AE789A88D2F853083F3E40040E5472DE2`.
- Earlier experimental ABI 3 CLI: `BE1A9814C40163229C556B7A379E51863C7F049251535095F9EDCE84A02346A9`.

1. Default: exit 1, empty stdout, no installation or Wang source diagnostic.
   Only the ABI diagnostic followed the archive path:
   ```text
   .wanglib ABI 3 is not supported by this runtime (expected ABI 2); rebuild it with `wang build-lib`
   ```
2. Earlier typed: exit 1, empty stdout, no installation. The ABI matched;
   source rechecking rejected `TaskOutcome.Ready()` at `entry.wang:14:9`,
   then reported missing coverage at `entry.wang:13:21`:
   ```text
   [E_PAYLOAD_ENUM_PATTERN] use a case of this exact enum with () or one payload binding (_ ignores it)
   [E_MATCH_MISSING] non-exhaustive match; missing: TaskOutcome.Ready
   ```

Both private Windows Jobs had 15-second execution deadlines, exited and
were reaped (2/2), and reader and archive hashes matched before and after.
The separate integrated check is `cargo test --locked --offline -j 2 -p wang-core --test typed_async_archive`
with the single shared Unit fixture and checker changes present.

## Foshan combined Phase-A receipts, local only

- Source candidate `17ea708b63625576874bf8380e0fd6b8ef5c8d8e`; regenerated MSVC runtime COFF SHA-256 `970fc23a3b388a3d90157501b26249989172ced515b8c19db656751e208262fd`. Enabled CLI SHA-256 `e84ed03a1502b25db17e86f25648f8c2373aaba362d1f3b0610ecf4ddd9809b3`.
- Enabled targeted groups: checked Unit/retained int32/archive groups passed 4, 3, and 4; scheduler/terminal group passed 5 including the guarded VM Unit scope/cancellation test. Same migrated fixture completed 100 ready-versus-cancel iterations in source VM, cold archive with loose source removed, and a fresh self-linked Win64 PE. All used its original completion/single-delivery predicates and each-iteration Arc baseline assertion.
- Two pinned historical readers rejected the actual generated archive before installation: ABI 2 at the compatibility gate, and the prior private signed-int32 ABI 3 through semantic recheck. The rebuild of this same source with the experimental capability off passed scoped checker/archive tests, rejected ABI 3 before install and ran the unchanged legacy race in VM and fresh PE.
- Time-bounded groups had no newly residual Wang processes. The C probe and VM scheduler tests cover the distinct outcomes and drain, but a distinct user-level three-way nominal observer on actual Win64 PE remains open. These are selected Windows groups, not the complete Phase A, retained fixture census, full gate, or permission to enable on main.

## B1: historical one-site reader refusal only

The isolated ABIs remain unchanged. On Foshan, take a **copy** of the Phase A
single-file `resumable_task_join.wanglib` from `772d513` and replace only its
source JSON token with System.Text.Json serialization of the shared checker's
`typed_unit_two_joins.wang.txt`. Use an otherwise empty directory. SHA-256:

- Previous enabled reader: `8FF8240A5F4E762C3C00D375CD9ECA3F5160AF05C779F5EB87BCA4D45394A86F`.
- Original archive: `7DBA468CC1D788C002F91D1CB0D14B95F29D3449C1D36AF7C998A862AF789C4B`.
- B1 source: `6D07999F2CED784B7B22C8D31EE40B19302F7500A855AF11D4AC64EF2EC549DD`.
- Modified copy: `F1DBFC481E490FF98D8DCF616B32DF68342C58849CD728F3AEF42629FDA094E5`.

`wang run two.wanglib` exited 1 with empty stdout and no installation.
The ABI matched. The older checker rejected `drain_two`, `final_trap`,
`partial` and `work` during source recheck, each with:

```text
[E_ASYNC_UNPROVEN] expected a Task, a channel or integer Arc, and at most two checked value captures
```

The private Windows Job had a 15-second deadline. The owned process exited,
the Job was empty and all hashes were verified again. This is not a B1
execution result. The candidate adds one in-process reproof to the existing
`--test typed_async_archive` group: verify each wait and its own operand,
ordinary spill identities and masks, then rebind a renamed second capture
and reject a second wait targeting slot zero instead.

## B2: previous two-site reader, negative control only

Use the existing `af3df87` typed reader and a **copy** of its one-file
`resumable_task_two_joins.wanglib`. In a fresh folder without loose Wang
source, replace only the JSON source token using System.Text.Json serialization
of the shared `typed_unit_chain.wang.txt`. The reader still sees ABI 3.

SHA-256:

- B1 reader: `9B4F0DA52CA1F35BD7731326DF0BDC1C84901CC08A4DD1F1C31BCEE4CD4E9D14`.
- B1 template: `47359F7F90886AB8C39DA1BC73B4B7F9F69C62CB2507174F9B0B797345F26A60`.
- B2 source: `B5F436C42DC1E440A88E130EAFA15890B4C90C0860ABAE3B9484FDCED6738B0B`.
- Modified copy: `C3FA9A9A3C230D57892A6A1FD2D89A537593D5D0CBBD12F3121E62C4D59C0851`.

The historical `wang run chain.wanglib` exited 1 with empty stdout and no
installation. Source recheck failed at the call from `drive` to `chain`,
`resumable_task_two_joins.wang:49:18`:

```text
[E_ASYNC_UNPROVEN] only main may start a unit consumer and only that consumer may start an int32 child
```

It did not reach PC3 validation. The private Windows Job had a 15-second
deadline; the process was reaped, the Job verified empty, and all four
hashes verified again.

This does not demonstrate a successful B2 writer, load or runtime execution.
The separate `typed_async_archive` group now includes both three-site
schedules: 0→1→2 with scalar spills and 0→1→0 with distinct Arc clones.
The third projection must be rebuilt after a source edit, never reused from
the checked plan for the previous bytes.
