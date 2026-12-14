# Private Win64 serial-i32 V1 source handoff

This is a **source dependency record**, not an activation, a test receipt, or a
release candidate. Base: `808eef9e2522df9a4d167b3990e6e313e6b911bc` (H2 + V2).
Reference only: `dad59596171b35142d6e4d259b1a6d96e7913eb6` (S3, not S3.1).
Do not cherry-pick the old compiler, scheduler, linker, objects or markers wholesale.

## Required before combining

* [ ] Both dialects need real `ir::Inputs::AwaitChildI32(&Expr)` and
  `Inputs::AwaitUnit(&Expr)` in the modern core. This AOT-only commit depends
  on the shared enum even in the off configuration. It does **not** compile
  against the base alone. No wildcard, fabricated projection, or synchronous
  fallback: Unit is rejected; signed delivery requires an enabled, authenticated
  site and the exact operand, once.
* [ ] Project the private build-time dialect identically in core and AOT:
  `WANG_P01_TYPED_ASYNC` unset or empty = off, exactly `1` = on, otherwise
  fail the build. The reference core's old empty-string rule needs changing;
  only AOT build-script projection is present here. The off compiler neither
  declares nor binds the three optional imports. Core must never create a
  typed start in an off project, including after cold recheck.
* [ ] For opt-in only, bring the checked projection forward, not a second
  parser or an unchecked descriptor. The reference Git blobs below locate
  the contract in `crates/wang-core/src/`; they are **not** replacement files.

| File | Reference blob | Required evidence |
| --- | --- | --- |
| `checker.rs` | `94cabfe7ae893d80460031565fd9ccf27b35f193` | Complete checked declarations, resolutions and types, including unshadowed private root start; no indirect/extern/initializer escape. |
| `checker/typed_async.rs` | `91770dd6f419c377ea6a71dba6d9c655d07ff743` | `async_start(id)` binds the resolved target and `AsyncOutput`; `is_async_producer` identifies only private signed leaves. |
| `ir.rs` | `5fb2e53e340650162db3a5400641a6334bf843b8` | Shared inputs and checked operand binding, no implicit Join. |
| `ir/resumable.rs` | `4880520daff8e9d0db94a6766c517de48f79edc5` | Exact child_start, child_site, child_edge, both checked instruction ranges, Jump then Stop, no Unit or local-deadline crossover. |
| `ir/typed_child.rs` | `8bf81bd1b81b777f7c14bbf6ed2e7469f90a67e5` | Nominal TaskOutcomeCase descriptors, live definitions, packed family, carry/kill/birth edge and policy. |
| `ir/typed_child/pipeline.rs` | `3e3a445f18ec23338fd6ab4cd4d227760b2072a7` | Both ChildStart::matches proofs over actual program, source, captures, operands, lexical identities, exhaustive matches, effects and masks. |
| `scoped_failure.rs` | `cd9eb4bed2b55cecc6b321e17aa8e36c348141af` | Fallible closure and `may_unwind_fallible_task` for observer, signed leaves and admissible helpers. |

## What moved

Exact S3 blobs under `crates/wang-aot/src/`:

* `typed_child/serial.rs` / `cde6ad88e3164c9ad0aac7e105c1d746abe73060`
* `typed_child/serial/lower.rs` / `a4e70ca7697779e1841c79e8fac6431e93e91228`
* `serial_i32_fs.inc` / `694e9cbef8f7802a0c163d58cf840d40c14d368d`

The new thin adapter and `lib.rs` keep the modern temporary-ownership path.
Only an ordinary, direct checked `main` call on the local Windows x64 MSVC
self-linker can start the consumer (int32 plus optional local Channel<int32>
borrow). Neither the consumer nor a leaf is exported. Validate both sites
before capture evaluation or cache lookup. Legacy worker, callback, packet,
hosted, plugin, test, generic Unit and one-child typed paths are not substitute
entries. The private compiler does not provide a new user-facing mode.

The existing catalog lazily binds only `wang_task_start_serial_i32_v1` (9 words),
`wang_serial_enter_v1` (6) and `wang_serial_consume_v1` (6), each returning one
word. A bound start participates in ordinary entry drain, including when the
source no longer uses its handle. The private freestanding x64 side requires
`WANG_PRIVATE_SERIAL_I32_V1=1`; absent symbols in a stale object are a link
failure. Never install an experiment in the production asset directory.

The five callback words are snapshot, signed PC, operation 0x5310, fresh token
and stage. No token value is a legacy control. Only successful enter on the
current TLS lease allows reads of the 18-word snapshot. Words 4..13 are live
scalar lanes, 14/15 the signed payload and terminal kind, 16 the live mask,
17 zero. Consume closes the delivery, not its physical pin. A separate 13-word
stage holds ten new lows, argument or leaf value, live and bool masks. The
heap-locked switch rechecks identity, epoch, terminal and layout, commits
the next binding and only then retires the old observer. Failure before commit
uses the old cleanup path. Roles 0/1 return 0x5301/0x5302, -1/-2 produce
0x5303; PC2 stops with 0. Cancellation or body failure is not a forged result;
protocol rejection is -1. The scheduler releases its own pin after terminal
notification and parent accounting. Leaves do not enter the handle registry.

## Not a case lease

Packet mode 4 and linked mode 5 remain reserved by the existing packet path.
Historical E3 handoff also used 4/5: none of its modes or callbacks moved.
The serial protocol never consumes a legacy resume bit, three-word callback,
or packet mode. The private C image rejects either case macro. Existing W4/W5
timers, deadline-only case frames, first error, stderr and test transport were
not migrated. Task Done/Failed/Cancelled is not proof of case Quiet or Stop.
A future case path needs an independent root-site certificate, distinguishable
entry, admission and notification debt surviving the last lease, and a stable
owner for a leaf after both ordinary pins could be gone. No case callback may
outlive its ticket, publish into another epoch, or cancel an external timer.

## Future directed gate, not run

After the shared checker and current-version side object exist, use a fresh
private self-link workspace and one grouped Windows acceptance. Check no
serial imports for an ordinary off control, enabled exact imports plus drain,
wrong-object link rejection, no Unit/one-site fallback, and real output from
the S3 source (`tests/support/typed_async_serial.wang.txt` in wang-core, blob
`ee021fad6fbfea04001a21d146eefc29441f3317`). Cover 4 → [28,46], 1 → [3,-57],
13 → [7,-185], and a middle trap after 28 with no second generation. The
optional cancellation witness must use live worker TLS and genuine Cancel;
test late token refusal only on the current valid snapshot. Avoid the old
positive single-child control: that lowering is outside this port. Use newly
linked bounded Windows Jobs with natural exits and zero owned processes;
do not execute saved images or credit V2, Hosted or platform parity.
