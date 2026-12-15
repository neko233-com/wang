## Prepared, not executed

1. Run only wang-core integration test simd_int32_extrema: three checks for exact typed/source-ordered IR, static scope/type/arity/effect rejection and module authority/shadowing. Do not run the rejected Wang programs.
2. Run only wang-aot unit simd::tests::signed_int32_extrema_use_baseline_packed_compare_and_selection. Inspect one or two exact reachable signed packed dataflow steps per compiled kernel, the actual baseline x64 machine instruction listing and the real AMD64 COFF definitions. Do not link or run the structural unit's Wang sources.
3. Use the same frozen default CLI for separate bounded source, build-lib, isolated archive, build-bin --no-plugins and actual PE steps on tests/simd-int32-atlas-bounds.test.wang. Expect exact ABI 2 main.wang and deps/pkg0/binary.wang with one checked binary link and required [binary, Simd]. Keep the archive alone in a fresh directory and check the immutable companion package bytes. Use stock runtime objects only. Require pre-execution ownership, exit 0, both EOFs and natural Active0.
4. Run the dedicated strict change validation once. Do not replay the particle example or old suites.

## Independent expected result

For x = [MIN, -1, 7, MAX] and b = [0, -1, -8, MAX-1] the signed minima are [MIN, -1, -8, MAX-1] and maxima [0, -1, 7, MAX]. With lo = [-3, -1, 10, MIN] and hi = [4, -1, -10, MAX-1], the clamped lanes are [-3, -1, -10, MAX-1]. Evaluations write the trace 1234567. Clipped indices for MIN, -2, 3, MAX, -1, 4, 8 in the eight-byte alpha row are 0, 0, 3, 7, 0, 4, 7. Reading those indices by hand and preserving the two sentinels gives aa01010408010508bb.

Each lane prints in its own row, followed by the trace and alpha bytes. Expected 95 bytes / 14 LF lines, SHA-256 F51D21120F9BCAC3EC9A98A8CF60C61D0EC98EBB0637AD602AF61D20D8952DE6. No CPU performance, other operating systems, opt-in effects, general SIMD tails, or whole number/determinism closure is claimed.

## W75 integrated verification

Three checked-call tests and one structural CLIF/baseline AMD64 COFF test passed. The initial combined test compilation reported an unresolved test-only `SymbolKind`; the fully qualified test name repaired this without changing product code. The actual source/cold ABI 2/Win64 atlas outputs matched all 95 bytes, including the independent scalar-tail oracle. The ABI2 graph was exactly one `binary` edge and required `binary,Simd`; the new PE self-linked without plugins. All five consumer Jobs ended naturally, exit 0, both streams closed, Active0; receipt `26C2F70CDC5865EF453A26687B7B2D05BC5603949F829A29B63AAFD972B0FDC4`. The targeted spec gates passed. No full SIMD or performance claim.
