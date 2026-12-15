# Bounded Windows checks (planned, not a receipt)

Use the checked source and current production objects. No C rebuild, private allocator hooks, broad suite or terminal OOM. The original fixed million-row column test is not a test of this list.

1. Run only `cargo test --locked --offline -j 2 -p wang-core --lib -- packed_float32_ --test-threads=1`. Five focused tests: two layout/growth cases and three checker/IR cases. The refusal injector acts on a 36-byte backing only, before any mutation. Check 536870910 by pure arithmetic, not by allocating at the limit. Negative programs are checker input only. Require no raw-buffer or dynamic conversion, no access from a different checked body, and both snapshot capabilities.
2. Reuse one verified default CLI for both inputs. Check the two files individually with `wang format --check`. Run [the functional input](../../../tests/fixtures/packed-float32-list.wang) as source, as a freshly packed ABI 2 archive in a source-free directory with separate empty home, and as a real self-linked Windows x64 PE. Record archive, package, compiler, dependency, COFF and image hashes, both output streams, exit status and owned process completion. No compiler fallback or stale cached archive.
3. Verify the 19 expected decimal lines below against independent binary32 words (ASCII digits and LF, 111 bytes; no diagnostic except the cold install notice). Expect initially 0/8, then 8/8 and 9/16 from the different bindings. Saved negative zero remains a copy. The new row is read from the existing alias at growth. Replacing index 1 evaluates the index once, then enters the independent zero-capacity owner and returns its first row. Ordinary List records the two operand calls, in order.
4. Build [the no-output allocation consumer](../../../tests/fixtures/packed-float32-allocation.wang) with the same CLI; run its self-linked PE in a fresh process with only `WANG_AOT_MEMSTATS=1` enabled for that image. The row-8 value is binary32 seven (1088421888). No print temporaries or allocator reuse expected: TWangStr 24 bytes, initial 36+1 and replacement 68+1 take 32, 64 and 128 byte buckets respectively, each with a 24-byte FsHdr. Expect `wang-memstats alloc_n=3 alloc_bytes=296 free_n=3 free_bytes=296 cur_bytes=0 peak_bytes=296` on stderr; verify actual, do not infer from exit code. This is a small fresh-process accounting check, not evidence of large-block recycling, absence of unrelated VM allocations or returning memory to the OS.
5. Validate only `add-checked-packed-float32-list` and `foundation --type spec` with offline OpenSpec strict. No other platform, generic layout, task transfer, allocator exhaustion or historical replay is covered.

## Numeric reference

For rows 0 through 8 use positive zero, -12.5, the smallest positive subnormal, largest finite value, both infinities, the existing canonical NaN word for input 0xffc12345, 1.5 and the copied negative zero. Read words as unsigned 32-bit numbers. The expected stream is:

```text
0
8
8
8
9
16
2147483648
0
3242721280
1
2139095039
2139095040
4286578688
2143289344
1069547520
2147483648
2
1
2
```
