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

## Measured result: Windows x64 MSVC

The five commands and both scoped strict validations passed on
`e58ed177748dc04bd1baeba47355d0a6fe0b25d2`, tree
`2ea4f8a3a1c3be392b782c21841b0c858bd5b672`. The shared default CLI came
from a single locked, offline build with two Cargo jobs. The Core, AOT
and CLI artifacts were all rebuilt. No runtime object was changed.

| Artifact | SHA-256 |
| --- | --- |
| CLI | `497951043846471DBD64155191798AB6B72027169FBEC926D9AEBCCF0D428A72` |
| main.wang | `5165671222E9FA48BA5BE2ED5FA78C210F873B2E0961767167473D4532B017DA` |
| binary.wang | `95E51460B8E2AF036618CB29F3922ADB351DEA8F93AC4EB1E48EC4543A7C48DF` |
| ABI 2 archive, both copies | `6F07205E0C35409131C6F4E46C72ABF9994DD57E0EF7BB5EC3FD42FF1A1B2693` |
| bin-aot manifest | `582091FFC57D468D547CA78599431B2CE7A1CC103481236AC08703A7CD5F9D3D` |
| linked AMD64 image | `088F7EBC2C3832190D9AE415C330254D5F983BC1F69AACF5312498410B268D63` |
| stdout on each execution | `1BE255F0C9F78C70ED82D5D455AB2FFDEF2877619221AAE6A2578CD2B586E475` |

The archive contained exactly the entry and its linked `binary` module;
both sources matched byte for byte. The loose input was removed from the
source directory before cold execution with a fresh home and a directory
containing only the copied archive. The linked PE ran from a separate
empty working directory. Each of the three outputs matched the 83-byte
oracle above. Only cold execution printed the two-module installation
banner on stderr. Direct lane magnitudes rounded to `0x5a000001`, while
the two real float64 intermediates narrowed to the adjacent even values.

Each consumer and validator entered a Windows Job before execution, exited
0, reached both stream EOFs and drained naturally. The native build had
a 45-second deadline, the other six commands 30 seconds each. The cold
and native runs briefly reported one active member at root exit; the
former reached zero by EOF, the latter after EOF, both before cleanup.
No forced termination or retry was needed.

Both `round-integer-literals-to-binary32` and `type-system-generics`
validated with empty stderr. The optional range check above was not run.
No full suite, separate native test harness, Hosted or other platforms
were tested here.
