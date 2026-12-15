# Focused Windows verification plan (not executed)

1. One bounded offline group on Foshan when authorized: `cargo test --locked --offline -j2 -p wang-core --lib -- ir::packed_read::tests:: --test-threads=1`. Expect six tests: three existing read/shared range cases, plus the write permissions matrix, precise binding and checked two-operand proof, and checker-only owner/view misuse cases. The read cases are directly affected by the shared proof refactor. Do not execute rejected or out-of-bounds Wang code, deliberately fail allocations, or repeat this group through CLI.
2. Reuse one from-source verified default Windows CLI (pin actual executable, dependencies, runtime objects and fixture). One format check, normal source VM, ABI2 package, default self-linking build, cold ABI2 without loose project sources/new home, and standalone AMD64 PE from an independent directory. Check archive has exactly one source module, no package links, includes required List/Bytes checks; no source fallback, plugins or cross-platform claims. Two more scoped strict checks: change `add-exclusive-packed-write-spans` and canonical `foundation --type spec`. Eight child jobs in total, each enrolled before execution with separate scratch, deadlines, raw logs, both EOF and natural active-zero receipt.
3. Compare the three functional streams with 22 LF lines / 108 bytes below, derived from independently encoded IEEE binary32 values. Widths/offsets: the three lanes at offset one become negative zero, min positive subnormal and existing canonical NaN; sentinels 2 and 6 stay untouched. Empty end returns 0. The length and capacity remain 5 after the edit; later append grows 5 to 10. Iteration 1 sees -9 then writes 7 and continues; iteration 2 sees 7 then writes 8 and breaks; a fresh read window sees 8. Nested own-owner early return is represented by the NaN input with the ordinary existing numeric normalization. Eight trace positions prove one evaluation per bound/index/value in left-to-right order.
4. Only lexical local PackedFloat32 read/write windows are covered. No runtime invalid-path execution, generalized borrow, memory pressure, allocator or performance assertion, and no full package/default suite.

```text
3
2147483648
1
2143289344
0
1073741824
1086324736
5
5
3239051264
1088421888
1090519040
6
10
1
2
3
4
5
6
7
8
```
