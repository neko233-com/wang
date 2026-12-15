## Context

A score combines a slice of features with a slice of coefficients. Both are `soa.Float32Column` values, with a concrete fixed-length `bytes` backing and four little-endian bytes per row. Retain the numeric dependency in `soa_float`; callers that only need raw bits do not opt into Math.

## Decisions

- Check negative count, then left and right. Prove rows are in 0..536870911 inclusive before multiplying by four and check the exact backing length. Check start before computing rows minus start. An empty interval must pass both checks; neither a short prefix nor a fabricated zero is returned on error.
- At every four-row iteration, `count - i >= 4` implies each start plus i is at most rows minus four. Multiplication by four gives a valid int32 offset with at least sixteen bytes left. `Simd.LoadFloat32` receives the actual bytes field, not an erased value, view or pointer. The two windows can overlap; no reads beyond either end, stores, scratch columns or padding are required.
- `Simd.MulFloat32` yields four binary32 products. Only multiplication is grouped. Literal lane extraction and a shared binary32 accumulator preserve the left fold. The tail uses the existing checked numeric reads and an explicit binary32 product before addition. Computing one subtotal per block, accumulating four lane sums, widening or fusing would change observable results.
- The existing inline `Result<uint32, int32>` separates all possible output words from invalid windows. Use the numeric bitcast only at the result boundary; observation of NaN does not rewrite either input. The caller keeps both backings stable during the call.

## Limits

This is a fixed ordering for one operation, not an optimizer promise, ownership extension, concurrent mutation guarantee, `@Deterministic` inference, platform-wide floating policy or timing measurement. The scalar and vector primitive suites remain separate. Reverting the package removes the new function; no stored column bytes require migration.
