# Focused Windows x64 plan

Source candidate only. Use the same freshly built default CLI for all five
commands. Copy `tests/float32-integer-lanes.test.wang` verbatim to
`main.wang` in an otherwise empty source directory. Bound each command
in its own pre-enrolled Windows Job and keep both streams.

1. `wang run main.wang`
2. `wang build-lib main.wang -o program.wanglib`
3. `wang build-bin main.wang --no-plugins -o native`
4. Copy only the ABI 2 archive to a fresh directory with an independent
   empty cache; there run `wang run program.wanglib`.
5. Check the native manifest and run the linked AMD64 `native\main.exe`.

Check the archived entry bytes and the imported `binary` module. Require
five zero exits, both EOFs and natural Job drain. The three application
outputs must each match these unsigned bit patterns, including the last
LF (83 bytes). Only cold stderr may contain the archive installation line.

```text
1509949441
3657433089
2147483648
0
1509949440
1509949442
0
1509949441
1509949441
0
```

The first four words are lane bits; the next two intentionally round via
binary64. The final four sum a full SIMD block followed by 0, 1, 2 and 3
scalar words. The exact integers immediately inside consecutive binary32
midpoints map to a common magnitude. In the tail, adding 1 to that magnitude
rounds back to it; subtracting the same magnitude then gives positive zero.
The fixture also checks both exact ties, their outside neighbors, the
direct int64 cast and scalar arguments. This is not a claim about automatic
vectorization, arbitrary reduction order or strict floating-point modes.

The unchanged refusal boundary can be inspected without running an invalid
program: `wang check range.wang --json` with just the line below must reject
the first operand at its magnitude with `E_INT_LITERAL_RANGE`. Never package
or execute it. Existing checker coverage: `checked_wide_integer_literals.rs`.

```wang
fn main() { let lanes = Simd.Float32x4(9223372036854775808, 0, 0, 0); }
```

Validate only `openspec validate round-integer-literals-to-binary32 --strict`
and `openspec validate type-system-generics --type spec --strict` for this
change. No runtime object changes or cross-platform claims.
