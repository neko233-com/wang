# Bounded verification plan (not yet executed)

1. On Foshan, use only `cargo test --locked --offline -j2 -p wang-core --lib -- packed_read_ --test-threads=1` (three tests). The tiny independent range table checks accepted extents and all representative relative indices; extreme signed inputs never allocate. Reject cases only invoke the checker with trusted inert examples; do not execute invalid-source fixtures or force allocation failure. Prove that a copied binding or a newly checked project with coinciding IDs cannot get the original lexical proof.
2. Reuse one fresh default Windows CLI for the consumer. Pin the executable, genuine dependencies, runtime objects and exact fixture. Check [one input](../../../tests/fixtures/packed-float32-read-span.wang) format, run source VM, create one ABI 2 archive, self-link one default Win64 PE, execute the archive without project sources using a fresh home, and run the actual PE from a separate empty directory. Verify one archive module, no package links, required Bytes/List, machine AMD64, no plugins/fallback. Two more jobs validate only `add-checked-packed-read-spans` and `foundation --type spec` with offline strict OpenSpec. All eight jobs need independent hard limits, both output EOFs and confirmed process exit with no active members.
3. Compare all three functional outputs with the independently derived 16 lines (87 ASCII bytes with LF). The offset excludes row zero (2.0); the first three words of the window are negative zero, positive minimum subnormal and the existing numeric NaN. Its nested ordinary call uses a separate owner. The empty end has length zero. A write then append after lexical exit leaves the old copied negative zero intact and grows 8→16. Continue and break leave their lexical iteration; a later append and fresh window prove no stale offset carrier. Trace entries 1 and 2 are the once-only left-to-right bounds.
4. Only lexical immutable read spans over float32 are covered. No writable views, escaping or borrowed parameters, generic List change, huge size, performance or generalized allocation/ABI claim.

```text
3
2147483648
1
2143289344
8
8
0
9
16
3227516928
2147483648
2
2147483648
1092091904
1
2
```
