# Windows verification: cold interface receivers selected by Boolean match

Checker source: `ade0a605dc336aeb33b33401c8e4b70c29f2347f` (tree
`1fbc8f829bc0bc6b5fca91ca58ca0cc9fdfe61bd`), directly on
`b81e89ce29f6b114be6aee1531ee75187218620c`.

## Measured checker-only gate

One Windows x64 run of `cargo test --locked --offline -j2 -p wang-core
--lib --test cold_bool_match_interface_receivers -- --test-threads=1
cold_bool_match_receiver_` passed **one library test and four integration
tests on the first attempt**. The library filtered 191 unrelated cases;
the integration target filtered none. Tests were:

- `cold_bool_match_receiver_proof_requires_direct_reachable_arms_and_no_guards`
- `cold_bool_match_receiver_accepts_two_ready_nominal_classes`
- `cold_bool_match_receiver_ignores_only_the_proven_unreachable_arm`
- `cold_bool_match_receiver_preserves_subject_reads`
- `cold_bool_match_receiver_tracks_either_reaching_nominal_arm`

The pure proof accepts complete checked class literals from all reachable
arms of the exact Boolean match. It adds no proof to a guarded match or
an indirect reachable arm. The diagnostics check both nominal branch
directions and the final wildcard, the original initiating call span
and reader/declaration notes, and earlier subject-read precedence.
No Wang program, rejected or healthy, was executed by this gate.

Cargo PID 131936 was enrolled before execution with a 180-second budget.
It exited 0 in 26.001 seconds; both streams reached EOF and the Job
naturally reached Active=0 without forced cleanup. The two reported
test executables and their depfiles were checked against actual Cargo
test targets and the corresponding source paths before being frozen.

| Evidence | SHA-256 |
| --- | --- |
| Gate | `5C9B9D0B27D9611B49564A37A0B784DD31FE723E92F4C3D5A624683D484D67D5` |
| Job | `A20635A651232400184A7A878F02842DF0D99718FCA952FCF0047C09CD1285E6` |
| Receipt | `E1C0E093D7EB4606EBB032E18C8076FBC465C6A3876929EB039C8F66BBD5D999` |
| Artifact manifest | `DADFD15D3B49153DA9A1ED1DF386285953F36895DB86A146084066506062283E` |
| Stdout | `12C45F9E72F647F1C2870F940005ABFDE04D7A1C025F8557D99263CA414F16D7` |
| Stderr | `8687AAA1C39F6B8C7D8A973AA4662DAD4576034335F6011CF38C3E50E8CBC139` |
| Actual library test executable | `7259336ABC26D39D81E91D1CAD611B4C466EE600CBDFC8C4AEF34876DADF92B3` |
| Actual library test depfile | `734B3D81DC676581B881B2BDC5748BFF3F2D5D62D17E00B5538510E1F375F7E0` |
| Actual integration test executable | `D6552574D9EAEC74A58B0358D393DB371F51A158D11E917988FC88D88032972D` |
| Actual integration test depfile | `21B711404B293B4969C303AED5CDE232200F2CCBC2E7E6694AD5D7CB7B0485C2` |

## Pending executable parity and validation

The healthy fixture `tests/fixtures/cold-bool-match-interface.wang` is
813 LF bytes (SHA-256
`6A360EF280E1EA481592A556D9FC806B839191CC20394BE24AFDFEBBA1B846B8`).
The planned Windows source, source-absent ABI 2, and actual plugin-free
Win64 PE checks each expect six stdout bytes `13\n26\n` (SHA-256
`E2AF40A83033B5CB12D2132156404DBABD000A6F13227B0BCCD8C0610C72F200`).
The cold invocation selects Early and the later call selects Alternate,
which have distinct checked implementations and read ready dependencies.
These consumers and strict verification remain pending. This does not
establish general indirect return flow, alias authority, guarded match
reachability, or a complete types, nullability, or error contract.
