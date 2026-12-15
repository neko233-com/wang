# W3b.3 · private Win64 receipt bytes, draft v1

**Source only, not executed.** This is an in-memory Rust convention under
`cfg(all(test, windows, target_arch="x86_64", target_env="msvc"))`. Its
parent is the [W3b.1 + W3b.2 receipt](private-case-receipt.md) at
`d40b9c83a1de062a127e864ae92977a1c42f7247`. That result predates this codec.
The fixed self-child probe still has its own unrelated payload. There is no
new runtime, command, flag, transport or executable entry point.

## Trusted inputs and bounds

The caller supplies **both** a nonzero run and a nonzero opaque test entry,
plus the full ordered list of resolved (key, display name) pairs. The header
is compared byte for byte to that local expectation; it cannot choose its
own identities, count or limit. Neither ID authenticates a process. The test
entry is not a path, name, address or generated-image credential.

This private profile allows 1..4096 selected cases (N), at most 2N+1 events,
at most 64 + 32(2N+1) = 262240 bytes at the cap. These are fixture limits,
not ordinary CLI limits. Reject larger inputs before allocating events. No
header-provided offsets, variable fields, string data or host struct layout.
All integers are unsigned little-endian. Offsets below are half-open.

## Header (64 bytes, exactly once)

| Bytes | Meaning |
| --- | --- |
| 0..4 | ASCII `WCTR` |
| 4..6, 6..8 | receipt version 1, case ABI 2 |
| 8..16, 16..24 | run, test entry |
| 24..28, 28..32 | N, reserved zero |
| 32..64 | raw SHA-256 of the ordered pairs, as in W3b.1 |

Start the digest with ASCII `wang/native-test/ordered-selection/v1`
(no NUL). For each pair, append key then name, each as a u64 **byte**
length followed by those exact UTF-8 bytes. No sorting, escaping or
normalization in the codec. Do not persist project-local keys as IDs.

## Events (32 bytes each)

| Bytes | Meaning |
| --- | --- |
| 0..4 | zero-based consecutive frame index |
| 4, 5 | tag, status |
| 6..8 | reserved zero |
| 8..16, 16..20 | epoch, zero-based ordinal |
| 20..24, 24..28 | opened, committed |
| 28..32 | reserved zero |

| Tag | Status | Ticket | Counts |
| --- | --- | --- | --- |
| 1 Open | 0 | yes | no |
| 2 Quiet | 1 pass, 2 failed in Init, 3 failed in Body | yes | no |
| 3 End Done | 0 | no | yes |
| 4 End Admission | 0 | no | yes |
| 5 End Deadline | 2 failed in Init, 3 failed in Body | yes | yes |

Every unused field is **zero**. Zero status means no extra outcome, never
pass. Only the final complete frame may be an End. No trailer, padding,
extra events, inferred status from text, or implicit Done on EOF.
A ticket needs a nonzero epoch and ordinal below N. Both counts are at
most N. The decoder checks canonical bytes including every reserved field.

## No settlement authority in bytes

Only the existing typed reducer can accept a trace. Open must take the
next selection with a strictly increasing epoch; Quiet consumes that exact
ticket. End counts must equal the actual opened prefix. Done requires all
quiet and the matching 0/1 exit. Admission stops before opening the next
case. Deadline requires the exact current ticket and a reported failure;
its final committed count includes that ticket, but it takes effect only
with the verified stop. Both stops require exit 86 and remain file errors.

Independent Job evidence is mandatory: admission before execution, clean
execution, root reaped, Active=0 and three complete EOFs. No Job or exit
facts travel on this wire. Framing or supervision failure contributes no
pass/fail/unrun counts. A parsed prefix is diagnostic only. The original
stderr stays separate; stdout is not an input. The production runner's
existing stdout/exit contract is untouched.

## Source witnesses and next boundary

The golden vector in `crates/wang-cli/src/native_test/receipt/wire.rs`
contains 224 bytes: two selected entries, epochs 4 then 9, two successful
Quiet events, Done(2,2). The digest for `(m0::alpha, alpha)` then
`(m0::beta, beta)` is
`5daeab7465e88e92b42b3ff3e736cf8381149fe0b9eeaf92d1436b4c5ab43135`.
Other fixtures cover quiet failure, both stop paths, stale local identity
and version, and incomplete observations at every byte boundary of a
deadline trace. They simulate Job facts, not OS process activity.

For a later approved grouped gate, the new test prefix alone is
`native_test::receipt::wire::tests::` (four tests). No previous transport
test needs to run for this codec. Still separate: binding to a compiler's
exact complete selection, runtime version and PE manifest; reviewing the
sole producer and its one-shot bootstrap; limiting and draining three real
streams under the same owned Job; and independently observing output,
stop and process cleanup. Do not use the self-child adapter as that bridge.
