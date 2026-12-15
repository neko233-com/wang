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
