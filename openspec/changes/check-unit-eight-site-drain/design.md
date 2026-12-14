## Scope and source

Base: local combined B2 code `410c7a6349463660a949ce0cb3eb1e322d0eacba`. The only migrated input is `crates/wang-core/tests/support/typed_unit_sequence_limit.wang.txt`. Its original is `crates/wang-cli/tests/support/resumable_task_sequence_limit.wang`.

Keep one discarded direct call to the worker at the root of main. The original already joins its **target** before starting the observer, not the observer itself. Do not replace the discarded handle with a named one, add an observer Join, sleep or exit early. The root scope drains the observer. While this obligation exists, no Wang call, alias, callback or task may enter main. The worker is not a synchronous driver.

## Checked transfer proof

One Task capture, eight ordered PCs, all target slot 0, targets `0x10000`, edges `0x0080402010080402`. Only PC8 stops. No child start, deadline, alternate, loop, writeback or retained spill. The target value repeats, not the ticket or any of the 32 checked await, operand, match and subject identities. Each PC accepts only its own checked delivery; a stale, repeated or wrong-PC delivery must fail before any body or state transfer.

| PC | Newly saved locals | Incoming | New | Outgoing |
|---:|---|---:|---:|---:|
| 1 | a0, s0, s1 | 0 | 7 | 7 |
| 2 | a1, s2 | 7 | 24 | 31 |
| 3 | a2, s3 | 31 | 96 | 127 |
| 4 | a3, s4 | 127 | 384 | 511 |
| 5 | a4 | 511 | 512 | 1023 |
| 6 | a5 | 1023 | 1024 | 2047 |
| 7 | a6 | 2047 | 2048 | 4095 |
| 8 | none | 4095 | 0 | 4095 |

The seven saved projections are bool and the five small literals settle to int32. Names here identify the reference source, not a whitelist. Match results remain ordinary locals: a7 stays in the terminal step and the sum executes only after all eight flags. No delivery is a spill, including slot 11. Cleanup releases initialized state before terminal publication; a cancelled waiter cannot resume via a late ticket.

## Integration contracts

- **Checker/IR:** both construction and whole-graph registration require the same typed spill profile. Retain ordinary source diagnostics for unsupported shapes. Keep the 12 ordinary slots and 8-PC bound unchanged.
- **VM:** one observer, eight registrations, no synchronous fallback. Pin PC7 replay, PC9 refusal, initialized slots and final scope release independently of stdout.
- **Win64:** reserve the private extra-width value 3 with owner off exclusively for this one-Task graph. Require empty unused arguments, an authenticated target, the full edges and the matched object. Do not compute unsigned width minus two for one slot. Keep delivery controls separate from data, including release-only 2.
- **Cold archive:** recheck source and recompute identities. No extra ABI value, stored proof, or bypass of old-reader rejection.

## Rollback

Stop new launches and drain before restoring the earlier matching compiler, runtime object and source package. Do not transplant active frames, silently execute Join or relabel the archive.
