# W149: parallel Windows x64 focused validation

One normal offline Rust compile on Foshan produced the Core integration test and
the real composite `wang-host` libtest for checked source
`816f20ece18a4ce38ae259611b9325ad6ee92e25` (tree
`fbfe4cb6ce1d9510bb543113d5576c6c2f076cf4`). It took 36.379 s.
The incidental Core libtest did not run. No stock CLI or new native program
was built or launched. Cargo exited 0 with both streams closed; its sole
remaining verified MSVC telemetry helper was retired separately. The compile
Job ended empty; this ancillary cleanup is not reported as natural.

Three exact focused cases shared one start gate and all passed:

| Direction | Exact selector | PID | Resume to OS exit |
| --- | --- | ---: | ---: |
| Ordinary VM Join | `checked_direct_join_admits_the_actual_pending_arguments_before_waiting` | 110580 | 148.284 ms |
| Native C host replacement | `hosted_archive_policy_tests::native_host_checked_archive_replacement_retains_and_rolls_back_its_ceiling` | 89476 | 164.120 ms |
| Native C host plain once | `hosted_archive_policy_tests::native_host_c_once_accepts_an_ordinary_checked_scalar_archive` | 15040 | 63.165 ms |

Actual common three-root overlap was 63.165 ms. First resume to last OS exit
was 165.951 ms. Matrix intake to first resume took 3.059 s, and intake to
last OS exit took 3.225 s. Each test exited 0 with both streams closed and
its Job naturally empty, with no forced cleanup. These times do not include
the separate Cargo build and are not a whole-Windows-suite speed comparison.

The Join case verifies real pending argument values, a single operand
evaluation, raw-view refusal before suffix/callee, copied-byte and opaque
scalar acceptance, and the unchanged same-stack control. The unrelated host
cases verify policy monotonicity and rollback at a VM safe point and the
ordinary C once scalar route, in-process. No actual native watcher thread,
DLL unload, generalized continuation support, Windows platform sign-off,
or other platform verification is claimed.

Two strict OpenSpec changes passed on docs-only descendant `0a352336`.
The initial Join checker warning (long requirement declaration) was fixed
in the spec only; no unrelated Rust case was rerun.

Evidence SHA-256: Cargo `64697F3C17E141F0A9D842FDB391991A208397D15081BFEA758EDF70C1ED1CD2`;
matrix `F32029E5B9D0A47350D49C06063EAB0144353F7C344A96F2BDDF4CAF7AD215B7`;
start/overlap proof `6CA1C9A4307DBDEB28C51275D85CF049EBE34FBC1CBF0A71130F106985BD7D59`;
strict scopes `F4D2F56C5F8DE9B493081E572B333FB242162ADD71085E391E319D9DF12A5586`.
