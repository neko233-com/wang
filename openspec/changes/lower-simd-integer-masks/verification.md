## Planned focused Windows x64 gate

- `cargo test --locked --offline -j2 -p wang-core --test simd_integer_masks`: three tests, all source checking/IR only, including rejected arity, wrong width/type, unchecked mode and unchanged capability/shadowing. Do not execute rejected source.
- `cargo test --locked --offline -j2 -p wang-aot --lib simd::tests::integer_mask_pipeline_lowers_to_vector_predicate_select_and_reduce`: one controlled Win64 test inspects the actual admitted kernel's CLIF for three packed I32X4 compares, vector bitselect, and a single vhigh_bits into I32. It rejects any extractlane/insertlane or helper call inside the kernel. It checks the same admitted function in a real AMD64 COFF including packed move-mask encoding, but neither links nor launches the input program.
- Use one shared default Windows CLI for five bounded healthy jobs: source run of exact `tests/simd-int32-mask-pipeline.test.wang`, build-lib, isolated no-loose-source ABI 2 cold run, build-bin --no-plugins, actual AMD64 self-linked PE run. Inspect the raw archive: WANGLIB version marker, ABI 2, sole byte-identical main.wang, server target, no package edges and `required=["Simd"]`; the ordinary empty source policy stays empty. Capture both streams, exact Job enrollment and eventual natural zero before any cleanup. Only cold may emit its expected archive banner. No C/asset rebuilding, optional tests or invalid source executions.
- Scoped strict for the new change and canonical `type-system-generics` (once if shared).

## Independent golden words

The fixture compares (MIN, -1, 7, MAX) with (0, -1, -8, MAX-1). Only lane 0 is below; the reverse only selects lanes 2 and 3. The arbitrary mask (1,0,MIN,2) proves neither sign testing nor bit blending is sufficient, and its selected words are (-9,91,13,MIN). A normal ordered float predicate contributes lanes 1 and 3 with the two signed zeros equal. Empty and full masks produce 0 and 15. A scalar state checks all six ordered eager observations across comparison, compression and selection.

Fifteen LF lines, **48 bytes**, SHA-256 `C12BC9CD173D1740B00CFB9701F3C78200C702985AA7D5C8FD5717591FE3CF4F`:

```text
-1
0
0
0
1
12
13
-9
91
13
-2147483648
10
0
15
6
```

Not run at this source checkpoint. Not a claim about all SIMD shapes, numerical reductions, floating modes, task/effect safety, throughput or other architectures.
