# W154: Queue equality, typed DLL paths, initialization and worker cleanup

Scoped Foshan Windows x64 evidence from `50241e74acd71124c497f6b6b7f02c7a1dadfa4c`.

- Same checked `Queue<T>` equality compares supported native element payloads in logical FIFO order after wrapping and growth without mutating either ring. The authored VM and standalone Win64 cases passed. This does not extend native equality to element types without a checked lowering.
- Windows native typed DLL loading accepts the tested Unicode spelling via strict UTF-8 decoding and wide Win32 APIs. The authored VM case and standalone Win64 case each passed with the same Unicode-named fixture DLL. Ordinary raw loading and non-Windows paths were not changed or certified.
- A concrete signed or unsigned cold match excludes only statically unreachable initializer edges. The focused checked-source and OpenSpec checks passed; uncertain edges and type errors remain checked.
- An ordinary timerless stock error uses the original worker's bounded cleanup. The corrected unit case passed without a forced process stop.

The corrected Queue and worker cases overlapped by 61.445 ms. The first standalone Queue and Unicode cases overlapped by 22.547 ms in separate bounded Jobs; both returned zero, closed both streams, and left no active process. Earlier passing cold-match and Unicode VM cases were not replayed. The candidate needed two test-only fixture corrections; it did not rerun the full suite.

This is local scoped evidence, not formal Windows or cross-platform sign-off and not implementation or validation of protected client distribution (D07) or multi-TB project support (D08).