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

## Measured Windows consumers

The one ordinary shared build compiled source
`f2378869e656d5541093773aacf7d1b333ac3302` (tree
`dac6a12c73ae92079403b12e6136bd2a36ba3433`). The two checker files,
healthy fixture and focused spec are identical to the checker candidate
above. The actual build Job (PID 103148) exited 0 in 25.552 seconds,
both streams reached EOF, and the Job drained naturally to Active=0.
The CLI is backed by the real compiler artifact, its three unit depfiles,
a new verified aggregate depfile, and exactly the four stock Windows
objects. The Host DLL from that build was not used or executed here.

The same healthy 813-byte source fixture ran directly, through a fresh
ABI 2 install without loose source, and as an independently linked and
executed AMD64 PE32+ image. All three emitted six bytes `13\n26\n`.
The cold initialization selected Early and the later call selected
Alternate; their methods read ready dependencies. The archive held
one byte-exact `src/main.wang` with empty `required` and `links` arrays
and the exact default module policy (`allow` and `deny` empty, no
profiles). Ordinary receiver methods and standard IO contributed no
serialized import or typed intrinsic requirement. The cold run used
an archive-only working directory and new private home after the
normal source and manifest paths had been vacated. Its only stderr
was the standard 88-byte install banner. The PE was self-linked with
`--no-plugins` from an independent fixture copy and executed directly
with no stderr.

Source, archive, cold, link, PE and dedicated strict verification
(PIDs 81104, 65636, 48020, 101504, 130876, 97884, respectively) were
enrolled before execution, exited 0, reached both EOFs, and drained
naturally to Active=0, without forced cleanup. Archive, cold, PE
and strict had transient Active=1 at root exit. No rejected program
or canonical spec validation was run in this gate.

| Evidence | SHA-256 |
| --- | --- |
| Shared build Job | `C8B62680940CA637E02B141923131C4CD24F80CD259BA2E666D6469769511A8C` |
| Shared CLI executable | `0B8A7FC7140D954864DB2A635591FE353A446B73D279E6D7969296733E7353BC` |
| Shared aggregate depfile | `BA5B939BDF43C0029D1528467596239D74798B3AD5D5F2EF5432D5B8AB9CC44C` |
| Shared build receipt | `90FF1D6B073FBCEDA02EFDC48532C94EE246DA1C2BE2BF65C8284EAAC3B896B6` |
| Fixture source | `6A360EF280E1EA481592A556D9FC806B839191CC20394BE24AFDFEBBA1B846B8` |
| Fixture manifest | `EA8612EC9DA53E2DE3F99988ACEC0F15BD7C8EBF52B7F6B34C9292CA999F159E` |
| Cold archive | `C19415C7F3470FE395F8DCD3566D3B9D736B478F2DCE0B0937CFC818827808F0` |
| Source-absence record | `E88C350188DE578386E09D0999AC0565BFB65A61D0F512A7597F450D937FA065` |
| Cold install notice | `CFA6D10DEA1FEDD09C4EF83D720C4FE0C9226ACEE8FE7BEE7F925EA6977EFDD3` |
| Win64 PE | `1A33CA0B36D18C272B816D3336AE90561A3FC27C1689A48F59F1EDA45ADDA8A3` |
| Native pack metadata | `57614F800E529378B254715124F03F5C5E681644B65F700B6A266E3DD8F64CA1` |
| All three healthy stdout streams | `E2AF40A83033B5CB12D2132156404DBABD000A6F13227B0BCCD8C0610C72F200` |
| Consumer artifact manifest | `95F207199468DB7F22EBD5F53AE51275CA6CC030260C2DCED34BA39BC0D2BCBA` |
| Consumer receipt | `EB31C8BEFCA53D97A5E4EC00857178F7F72E17CCC64D20C9B7FD8C949A9D6C96` |
| Dedicated strict Job | `30343E03D46C85A7241C63623F2E02712E8D81D5C29C5183746AE6B3F7540966` |

These gates verify the checked Boolean selection of exact cold
interface receivers and the named ordinary Windows consumer. They
do not establish general indirect return flow, alias authority,
guarded match reachability, or a complete types, nullability, or
errors contract.
