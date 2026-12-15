# Focused Windows verification plan (not executed)

1. Foshan only, one bounded `cargo test --locked --offline -j2 -p wang-core --test fixed_array_fields --test fixed_pod_stride -- --test-threads=1` (2 + 7). Shared IR tests mutate the checked field/owner/operand and call pure `checked_slot` for negative and extreme values; rejected sources are check-only. No intentionally invalid Wang program or allocation failure is run.
2. Reuse one frozen exact default CLI, after verifying current source, cargo artifacts and runtime asset identities. Format-check only [this fixture](../../../tests/fixtures/dynamic-inline-pod-index.wang); execute source VM; produce one ABI2 archive and default self-linked AMD64 PE with plugins disabled; execute cold ABI2 without loose project sources and actual PE from independent directories. Require one identical source module, no links, List capability as used by the fixture, rooted finite job/dual EOF/exit/natural Active=0. Validate only `read-runtime-inline-pod-indices --strict` and `type-system-generics --type spec --strict`, sharing the canonical check if another member of the same batch needs it. No other tests or platform.
3. All three functional streams must equal these 13 lines and 90 ASCII bytes (including LF). Independent IEEE binary32 (−2.5), signed small integers and full-width integer shifts/masks determine the expected values. The scalar at nonzero field offset proves no adjacent field read. Four stored lanes are selected by a runtime loop, two full uint64 words preserve their top bit, a selected nested record is passed by value, and the literal path still returns the second nested point's x value. Trace 10, 20, 30 proves the receiver precedes the index and neither duplicates effects.

```text
3223322624
-12
5
-9
37
9223372036854775813
18446744073709551615
4294967295
-19
7
10
20
30
```

## Observed core proof only: Foshan x64

The exact source commit was `269e3b38f270b6df52641b99c1b4a8a7a144ba84`, tree `c7b1c1849cf747065c2c851d68171c9bc7fc9333`. The source input manifest (19 paths; exact blobs and physical SHA-256) was `FD79EBB06EE29A8B41B1DD6EFCBFA963E8AF1D0D010AE1156279BFD1F4480425`. The original plan above was unchanged while testing.

The single authorized core command passed **2/2 fixed_array_fields and 7/7 fixed_pod_stride**, zero filtered. This includes the existing literal and layout behavior, comparisons against same-width nominal values, a synthetic wrong field/owner/operand in the checked IR descriptor, the signed boundary on the pure selected-slot helper, and static checking of the new normal fixture. The new fixture itself was not run. No out-of-bounds or rejected program was executed. Existing valid programs inside these two test targets were not separately rerun.

| Observed executable / actual dependency | SHA-256 |
| --- | --- |
| `fixed_array_fields-48431bd8b20477a4.exe` | `61C3A7E1BB1B4382CAFE1DCF55749A8D5E065B1D648706626B25EE0BD99F5B4A` |
| Its `.d` | `2B1E25F930B6977B2E79CB8D0F5306079D645EBF4A6B1CC077B96ED92667F455` |
| `fixed_pod_stride-4b48d57f9f20bbd1.exe` | `C06FF2BE5BD47E37BFB0F6388A86A515AC92D1CE658BBFC297C754D97BD720C5` |
| Its `.d` | `D65056FB8A3ECA00990598DC7FD2E811F57259A191F7F2E3BA3937FE31A7AC6D` |

The Cargo root PID 30008 was enrolled before execution, exited 0 in about 20.17 seconds, produced both raw stdout/stderr EOFs, and naturally reached zero active processes without forced termination. Its `test.out` SHA-256 is `0DC7C7222255EE39CA72B41C46C78F34953674205F2EC756CCB0FAB2572E1612`; `test.err` `2FF3BC9BBF757FDE649CEC109379F3C71F98F392E203D62A32C1179BB9A7F282`; artifact manifest `A9D63082BE9CF5D3A36A335BC92CFA68F1620B78FFC31F36EE673B2481F49E14`. The 14-item receipt index SHA-256 is `354E658A2DE395174ECA739604FF0CE4603730030D6844E75F24E458C1EF7813`.

The common default CLI, fixture format, actual source VM / isolated ABI2 / Win64 self-linked consumer and scoped strict validations remain **unmeasured by this record**. This core gate does not establish a new ABI, boxed representation, raw storage access or any general container/view contract.
