## Planned Windows gate

Use one exact frozen default CLI embedding the revised `utf8.wang` bytes.
The checked-in fixture, not any rejected Wang program, is used for the source
VM, a truly source-free ABI 2 archive, and a self-linked AMD64 PE with plugins
disabled. Require the two exact source modules (entry and embedded `utf8`),
one directed package edge to `utf8`, required package capability `utf8`,
and default policy. Bytes and Crypto builtin calls still go through their
existing checking path. Build and run in separate private directories;
verify real image, exit, both streams and natural process cleanup.

The checker-only tests reject an erased or raw owner and unsigned or erased
bounds, and exercise the existing Bytes denial. A pure memory helper test
covers geometry before validation, relative errors, valid sentinel-bounded
data and exact-end empty data. No failing Wang application should be executed.
Run only the dedicated strict validation after coordination.

Independent hexadecimal oracle: take bytes 6..11 from the constant packet;
take byte 1 as the first complete scalar, save bytes 2..5 independently, then
append bytes 5..11 after the budget refusal. Three argument evaluation
markers accumulate as 123. The final line is the original packet with only
the explicitly written offsets 2, 3, 4, 6 and 10 updated. All output is ASCII:
11 LF lines, 97 bytes, SHA-256
`4B282B3E4D486221E5B27265898C9E0760632C403AC427BE7C6610E66B543FBB`.

```text
123
efbbbf005a
0
41
chunk_too_long
-1
0
f09f8db5efbbbf005a
0
efbbbf005a
ff41000000b500bbbf0059fe
```

This record is source-only; no compiler, runtime, OpenSpec or platform gate
has been run on the candidate yet.

## Separate fresh-owner continuation

If this follow-on is included in the approved group, check only the exact
new test in `crates/wang-core/tests/utf8_snapshot_window.rs`, then run the
ordinary `utf8-snapshot-owner-growth.wang` witness with the same frozen CLI.
A fresh `Bytes.New` owner can still grow after an immutable snapshot; the prior
snapshot retains its bytes after owner mutation. Expected stdout is
`41005a\n8\n42005a\n`. An already exposed alias and an exposure by either
bound still fail the growth check. These are compiler-only refusals.
No previously unproved owner or TCP-window eligibility is restored.
