## 1. Implementation

- [x] Fixed the native Math.Round helper in place, without changing the VM, function signature, or other numerical operations.

## 2. NEKO233 Windows x64 evidence

- [x] The exact `a811c02` baseline matched VM/PE for typed float32 comparisons of signed zeros, subnormal, infinity and NaN. Ordered NaN failed with `cannot compare NaN` in both (exit 1). No comparison code changed.
- [x] Before the fix the standalone PE rounded the nearest below +0.5 to 1, its opposite to -1, lost the sign of -0, and changed 2^52+1 to 2^52+2. The bit fixtures retain the expected original input rounding class.
- [x] `cargo test --locked --offline -p wang-cli --test math_round`: 1/1; source VM, real built/loaded `.wanglib` VM and an executed new default self-linked Win64 PE all returned the golden bits `0 / 9223372036854775808 / 9223372036854775808 / 4841369599423283201`. The new Wang fixture and existing player-math fixture passed 6/6 each in strict VM/native, 0 native unsupported. Wang format and strict scoped OpenSpec passed.
- [x] Regenerated local runtime COFF via the existing Windows script. The modified runtime-types object remains ignored; tracked FS COFF is byte-identical. Staged diff check passed.

No full stable gate or non-Windows run.
