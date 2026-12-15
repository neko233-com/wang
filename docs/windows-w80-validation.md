# W80 Windows x64 local verification

Final stock product snapshot: `65aa0c73d9e0c2335d11bcd1d5fdcb3d63d77547` (tree `12d07addbbe1b4d62e1cf4250475804a753d6738`). Windows x64 only on Foshan. No full repository suite, actual MSI install, hosted or native Join, other platforms, or GitHub Actions.

## Ordinary Join

The two reviewed Join commits were replayed unchanged from `c1bb2dbb2e09e6e59f738d21de9e4641e66ec68a` onto the final product. The actual test used a stock Windows CLI compiled from that dedicated Join candidate, not a private flag or the final shared compiler. Its first local producer rc0 and ancillary cleanup are preserved separately; its independent cached confirmation returned naturally with identical stock bytes (SHA-256 `E10CB9C76188ECC3E46D0D08E42DB32ED5619A3FB4C99EACC9D888F30BC2025E`).

Four bounded Jobs were measured: a stats-unset run, ABI2 server archive build, observed source, and observed cold run from a directory containing only the matching archive. Both observed runs reported one actual linked wait, one dispatcher return, one suffix terminal success, and one correlated completion: `linked=1 dispatch_returned=1 suffix_terminal=1 complete=1`. All three runs printed the same 20 bytes, and the unset run did not emit diagnostics. Each exited naturally with both streams closed and zero live Job members. The first check of the evidence wrapper stopped before starting a Job due to locale-sensitive file-name ordering; the checked source and binary were not changed. Program receipt SHA-256 `BCFD193ED68C2A150CFF86EB767E87228E3F69F9D9A94DE794769FC4299A5ADB`.

Default admission is limited to checked, global-free non-watch one-shot ordinary Windows entry and same-root live task ownership, with at least two actually started workers. The optional environment setting observes, never enables, this path. Inline, explicit Resumable, cancellation, normal failures and other entry models were not individually retested here; no general scheduler signoff.

## Shared stock and scoped tests

One locked, offline build of the final source produced CLI, Host and Embed with true rc0 and dual EOF, followed by separate forced cleanup of the only positively identified held compiler helper. The independent cache confirmation observed five actual fresh artifact events, exited naturally, and preserved all frozen artifact bytes. Original receipt `8E7606F06DF1AC6505B77C45379CF3C67F4AD9B2458BD36761AA493A77F1431F`; natural readback `DF244CB051AA5018CE9C87E6018693BF3A794C4C7D77284D4E9CB63F4844E542`.

The selected Rust AOT test emitted an x64 COFF object for checked mixed numeric assertions. One separate Core test proved that the exclusive buffer's checked growth and read/write windows remain eligible after the checked synchronous SIMD operations. Both authenticated test executables ran exactly one selected test and drained naturally with dual EOF and no live Job members. The scoped Cargo producer's identified compiler-helper cleanup is separate. Index SHA-256 `A9270510A982D41F569CF5B94E1A5F253CF5B10179E5F693559691DB2F977711`.

## Healthy Wang programs and agent tooling

Three programs used the same final frozen Windows CLI for source, an isolated source-free ABI2 cold run and a newly linked Win64 PE that was executed directly. The executable tests were bounded; all reported natural zero exit, both streams closed and no active Job members.

| Healthy scoped program | Exact stdout bytes in each route | Receipt SHA-256 |
|---|---:|---|
| Exclusive SIMD packet, in-place growth and scoped read/write windows | 51 | `29993745D346DBCB712F0FDB147FC172E0C12CC29E366A62B737ED4F57510715` |
| PCM16 WAV channel extraction and range/cap controls | 186 | `BF67D881442B9D099DC948E15472547D75938BD72CF9D42727D27EC77F873962` |
| Mixed signed, unsigned and floating assertions with ordered argument effects | 9 | `56ABCBA8DA524B8A9E56BB323D72159E1267174F0B510C741CF4D9760854C3E1` |

SIMD retained eligibility only for exact previously checked owners and does not widen TCP, native authority, or unknown calls. WAV validates the complete input before allocation and avoids a payload-sized temporary buffer by design; the output test does not measure allocation counts. Native `AssertEq` and `AssertNe` share the checked numeric result with VM and leave ordinary operators unchanged.

Two same-stock direct `wang test --list` calls verified the new workspace JSON and the existing standalone JSON. The `--all` form identified the two nested members by normalized member-relative path despite duplicate names and respected the scoped group. Exact outputs were 545 and 243 bytes; the owned workspaces and temp state stayed unchanged, and both exited naturally with empty stderr. Tests themselves were not executed. Receipt SHA-256 `2F93B3A74DD8FFA7C474B71797D3A3E58CBE415E5FBA070ADDC434C7919CE6F7`.

## Windows packaging and specs

Two sealed MSI input files were checked once on the separate exact test-corrected source `26db38a2`; both scripts are identical in the final product. The normal `-PreflightOnly` entry reported the two expected digests without writing the inputs or creating output or staging. The controlled binder read the two sealed staged files with exact independent hashes, and the scratch directory remained clean after natural exit. The initial honest test failure was an inventory comparison that assumed filename ordering across locales; the test now uses case-sensitive membership, types, and hashes. No real WiX, MSI install, upgrade, rollback, or guest was run. Positive receipt SHA-256 `E11E230085EFB3C01E4E83865B906C9EE0ADA65A0BBA4FCF58CD239D6DB0B8DC`.

The dedicated Join and workspace-test-list OpenSpec changes passed two exact local strict checks; no canonical or whole-spec run. Index SHA-256 `E42469F5C09CE0DDE70E710243BB4EF7F224A949FD882F618121A4D94E1EEBA3`.
