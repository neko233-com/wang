## Planned focused gate

- `cargo test --locked --offline -j2 -p wang-core --test simd_float32_tail_windows`: exactly three pure checked-source tests, including verified int32 operand order/arity, policy and statically rejected shapes. No rejected Wang program is executed.
- `cargo test --locked --offline -j2 -p wang-aot --lib simd::tests::float32_tail_accesses_are_bounded_before_any_payload_load_or_store -- --exact --test-threads=1`: one scoped object-only test on Windows x64 MSVC. Inspect production CLIF for logical length/header offsets, guarded dispatch, zero without a payload-pointer read and a common non-writing rejection edge. The real positive branches have accesses of 4, 8, 8+4 and packed 16 bytes with little-endian unaligned flags. It then builds an AMD64 COFF from the same checked native functions; no generated program is linked or launched in this unit.
- One immutable default CLI for five healthy steps: source run of exact `tests/simd-float32-tail-windows.test.wang`, build-lib, isolated no-loose-source ABI 2 run, build-bin --no-plugins, and directly executing the actual AMD64 PE. Inspect one archived module with byte-identical main.wang, no package links, `required=["Simd"]` and the empty default module policy. Source, cold, and actual PE must have the same raw gold. Only the cold banner is expected on stderr. Record actual BeforeExecution, exit status and both EOFs, and wait for natural owned Job drain. No old tests, C/runtime assets, rejected program execution, or other platform.
- Validate the dedicated `check-simd-float32-tail-windows` change strictly and coordinate the affected canonical specification once. There is no P0 row closure from this scope alone.

## Independent output and canaries

Each group prints the requested count, then four raw binary32 words with LF separators. For counts 0 through 4 the known prefix is minus zero, least positive subnormal, signaling NaN word 0x7f812345, then negative infinity. Every omitted word is zero. The source reader's exact-fit logical window starts at unaligned byte 1; stores start at unaligned byte 3 both in an exact-fit buffer and in a larger buffer with a sentinel suffix. The fixture verifies seven eager argument observations, value-copy independence, all untouched leading and trailing bytes, empty-at-end and empty-buffer operations, plus the signed-zero/doubled-subnormal bits of a finite vector add. The output is **25 LF lines, 113 bytes**, SHA-256 `50B74ED391A81D9A756A282436C86DF06DAF82B05ED740A1F6CE03B0D7826948`.

```text
0
0
0
0
0
1
2147483648
0
0
0
2
2147483648
1
0
0
3
2147483648
1
2139169605
0
4
2147483648
1
2139169605
4286578688
```

Source and plan only; no compiler, sample, strict or artifact gate ran here.
