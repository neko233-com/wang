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

## Observed source / cold ABI 2 / Win64 completion: Foshan x64

The positive consumer used exact combined source `7d9e833dc2f8ee740e81ae1a702f07e6f08c98b8`, tree `3a6f665b5cdac9916ca4472a3360381e8a0db8a8`, and unchanged fixture SHA-256 `877323BFF3D37BBF0C267C68C1F0758FB0E0E8ADE5975BF51CA485AF25AFDAC1`. The single default CLI executable SHA-256 was `8829E47324614D7ABA727C57D44429FEA19F79E82FD40A13A3B85B2E83BDC041`, producer receipt `78B8F7DC222C6ED9693BB7EFD3C1CC3EB41058472DEB08A87EA66B7999C330D0`. It had genuine rebuilt Core, AOT and CLI Cargo units and a verified new aggregate dependency file `46B888B70517A51660BB8B6F6CE6618E138720C06825C5B479CD3B685649E261`. The producer PID 92908 exited zero with both streams at EOF and no remaining children, without forced cleanup.

**First four observed jobs:** format PID 41740, source VM PID 50124, package PID 131976, native self-link PID 53296. Each actual owned child exited zero, both raw streams reached EOF and active count reached zero naturally. Source VM already matched the independent oracle below. The outer harness then stopped with exit 1 before cold/native execution or spec validation because it incorrectly expected the serialized capability list to include List. That stop is retained, not counted as a passing harness.

The real archive is WANGLIB format 1 / ABI 2, entry `main.wang`, one byte-identical source module, zero links, exactly `required=[]` and a default unrestricted policy. Its ordinary `List.New` is reachable (the VM trace includes 10, 20, 30) but is not a wired package import or a PackedList typed intrinsic. [The R14 specification](../../specs/hot-reload-modules/spec.md) describes collecting packaged imports. The current loader rechecks the packed source; ordinary resolved builtins participate in the checked active policy independently of the wire list. The continuation checked the exact empty list and all other metadata, not a less restrictive capability rule or a repackaged archive.

**Only the four previously unstarted jobs** ran in the continuity gate: cold ABI2 PID 77904, real Win64 PE PID 77712, strict change PID 44108 and strict canonical `type-system-generics` PID 106740. Each was enrolled before execution, returned zero, closed both streams and reached zero active members naturally; none was forcibly stopped. The cold scratch directory contained only the unchanged archive and got a new application home. The exact existing PE was copied into its own directory and run with a separate empty cwd, with no plugins, requested pruning, or appended payload. Both specified OpenSpec checks were valid. No other canonical spec (including foundation) was run here.

| Artifact or result | Size | SHA-256 |
| --- | ---: | --- |
| Source VM / cold ABI2 / AMD64 PE stdout, each exactly 13 LF lines | 90 B | `F2E14CFB1D95312D9E59589B5D605DE5D476CD22ABBB1322A9F84B7AF7B0A042` |
| Unchanged ABI2 archive | 1,671 B | `05327021647F1BF31541191F0D5BB0280EA82E96505A83C9982A68B82EF263EE` |
| Unchanged standalone AMD64 PE32+ | 10,752 B | `FEEC0D932F06EB2DE5D996F11A66C535E6E36198A85BF9FCE860FC7447F079CA` |
| Native pack metadata | | `6562C4A64528C47F21F716CB55B488BC396FD78E1F5F00CE7B8771F0330DBA02` |
| First four jobs and original oracle stop, immutable proof manifest | 30 files | `136821A32C91C24F2C6741A7618388C8EB3F729084631A5704B5FB77ADD9501C` |
| Continuation receipt index | 30 files | `84A940E6A05DB4558BC7F0552B997F1855031C53B04CA134B14E9491DBB535A2` |
| Continuation functional manifest | | `F3046C1D9927801BEED24B6BF756E222FA143829699C3540E22263CE14E65CBE` |
| Strict change / canonical result stdout | | `7E8C3629535F1DF0ABBDE04048F41409BB435EB05ECCF95617FD79D50C9FCE55` / `37BCD2318B69E6989AD316E0EA4D3A7592DF5C810491858D4AD55D4E4C35D727` |

The healthy output covers all lanes of the four-element value, a one-element field at nonzero offset, wide unsigned data, a nested POD copy, the preserved literal path and receiver-before-index once-only effects. This certifies neither runtime behavior of deliberately invalid indexes nor a general array, boxing, allocation, raw-view, ABI, cross-platform or full-suite claim. The first four jobs and core tests were not repeated.
