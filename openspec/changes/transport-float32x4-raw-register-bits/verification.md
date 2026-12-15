## Planned focused gate

1. Three core tests under cargo test --locked --offline -j2 -p wang-core --test simd_float32_raw_bits: check unary concrete result/argument and eager identity, static type/scope refusals without executing Wang, and Simd authorization.
2. One default Win64 AMD64 structural unit, simd::tests::float32_raw_bits_use_one_packed_bitcast_with_no_memory_or_float_operation. Check actual by-value signatures and an exact entry block bitcast linked from the argument to the return, no other reachable instructions. Match only the known FnState default-return stub with no predecessor, prove it is unreachable, and verify its entire typed zero construction. Emit and parse actual x86-64 COFF with both compiled function symbols; no linking or application execution in this unit.
3. Use one frozen default CLI for the same healthy fixture in source VM, build-lib, isolated cold ABI 2 VM with no adjacent loose source, build-bin --no-plugins, and direct execution of that newly linked AMD64 PE. ABI 2 must contain one unchanged module, no links and exactly Simd as the serialized capability. Observe both streams and verified natural process-tree drain in distinct bounded BeforeExecution Jobs.
4. Dedicated strict: transport-float32x4-raw-register-bits. Canonical scope coordinated separately, not assumed run here.

## Independent gold

The first direction starts with integer lane literals and uses only an existing raw float vector store afterwards, with bound and prefix/suffix byte checks. The second direction starts with different external byte words and uses checked integer lanes and a real integer mask afterwards. These are not a round trip through the new pair. A negative signaling NaN and a different positive quiet NaN detect any accidental canonicalization. Signed zero, positive and negative subnormals, finite bits and both infinity signs preserve their words. Output 10 is the independent sign mask (lanes 1 and 3); 12 is the one-evaluation trace.

Expected: **10 LF lines, 84 bytes**, SHA-256 95311E9204DDA9F3F2C28AF2A3303BFF51CDE40AC21CA975308E372FBAE1423A.

```text
2147483648
1
4286653253
2139095040
2143564304
-8388608
1065353217
-2147483647
10
12
```

## Actual scoped compiler evidence (Foshan, Windows x64 MSVC)

Both jobs ran sequentially on exact source 0722d31165d480c2491a69425caf5b37874c44a3, tree 15fccc6b1cfae9e47d109f5bac0abff4dc62ef63, with the planned locked and offline arguments. The 180-second Jobs enrolled before execution; each returned 0, reached EOF on both raw streams, and reached Active=0 naturally without any forced stop. No other Cargo root was present at either enrollment.

| First-pass scoped result | PID and wall time | Raw evidence SHA-256 |
| --- | --- | --- |
| Core 3/3. Exact eager unary operands and return carriers, independent static refusal controls, and the existing Simd module authority. | 107836, 24,963 ms | Job A46BFF453395D29FF3F25E6C18A746603F14B48BCFD58EC09279D1EBC1B2EF77; frozen executable/dependencies 82494A576F87F18ED65A67E86E4318512D7C3A8A08048FB6E5B902E6DE44A9F6 |
| AOT 1/1 selected unit. One real packed bitcast and its linked SSA return are the entire reachable body for each checked by-value direction. | 74524, 28,869 ms | Job 5AC7873914A4386C193B4B5408AAA1886788049BDB3156770123A1C9A5D766CE; frozen executable/dependencies 28D779F7B2F141005475433ED50AC11CD44157930E6CD2AEA30FE472CB3C8D65 |

The AOT unit identified the compiler-owned default-return stub, verified that it has no predecessor and is unreachable, and checked the typed zero/vector splat/return dataflow separately. The successful live leaves contain no memory, allocation or numeric instructions in CLIF. The same unit emitted and parsed a genuine in-memory x86-64 object defining the two checked functions. This verifies the lowering, not a specific machine instruction sequence or spill behavior. No rejected Wang code, native sample, default CLI, or OpenSpec command ran.

The healthy source, source-free ABI 2, direct linked PE and dedicated strict gate remain pending. There is no broader determinism, effect-admission, FP arithmetic, platform or performance claim.

## W71 integrated consumers

On the exact Win64 product tree `dea587fecdd677c19642cf798c12f5a774c3f511`
(tree `2ecbfc8f05b1e38531f618b6390b9cf308b36ae7`), all five scoped product
steps and the dedicated strict OpenSpec check passed. The same CLI built
the archive and the default self-linked program. It did not use a plugin
or an external linker.

- Source VM, a separate directory containing only the ABI 2 archive,
  and the actual Win64 program printed identical 10-line, 84-byte stdout
  (SHA-256 `95311E9204DDA9F3F2C28AF2A3303BFF51CDE40AC21CA975308E372FBAE1423A`).
  Only the cold launcher wrote its normal one-module install notice to
  stderr. The two directions start with independently seeded inputs.
- ABI 2 file SHA-256
  `D1768CE4D0BF3064140616AA13080D65520E5FE90DF3EAC8C83C8AF2DE2DF9BA`:
  exactly one checked module, requires Simd, no archive dependencies.
- Genuine COFF SHA-256
  `9F6A9E60BCA0A2B8F725EE5FAA5A14D235DEB2B9851472B903F94CA6A17BBD99`;
  independently launched AMD64 PE32+ SHA-256
  `9EECB358EEBC4913FBF8EC090DF9DE92A64F2E199C91A18D5E231770E5F00E6B`.
  It listed only kernel32, with no delayed imports.
- All six processes were admitted before execution, drained both streams
  and ended with zero active processes naturally. Consumer receipt SHA-256
  `B71CFC0107812CB0A43F293466310E729637EAC81ABE279C84FBF774EEE42988`,
  scoped strict index
  `5EE7459E8077CE9860E45BBAB2E98DD285AEF85B0A8063AC37A9D51000E5068A`.
  This is not full SIMD, other OS, task, or production acceptance.
