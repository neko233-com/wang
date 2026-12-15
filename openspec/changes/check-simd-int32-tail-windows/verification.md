# Windows x64 W76 verified scope

The [W76 local result](../../../docs/windows-w76-validation.md) records the four targeted tests, five bounded application jobs, exact output and focused strict validation. This closes only the checked signed prefix slice.

## Source checkpoint, not measured

1. Core integration simd_int32_tail_windows: three check-only tests for concrete and ordered operands, distinct IR and memory access kind, static refusal and Simd/effect scope. Do not run rejected source.
2. The single new AOT test simd::tests::int32_tail_accesses_are_bounded_and_preserve_integer_registers inspects the checked ordinary load/store kernels. It shares the typed control/access verifier with the existing Float32 unit, checks exact 0/4/8/8+4/16 and logical length before the pointer, proves no float carriers, and observes real AMD64 COFF symbols. No linked sample execution in the unit and no repeat of the old Float32 app.
3. With one actual shared immutable CLI and the stock runtime, run only tests/simd-int32-tail-packets.test.wang: source VM, build-lib, isolated cold ABI 2, no-plugins default self-link and direct execution of the resulting AMD64 PE. The archive has exact main.wang, zero links and only the Simd wire capability. Compare exact raw output and expected cold-only stderr banner. Pre-enroll separate bounded Jobs, then verify root exit, dual EOF and natural Active0.
4. Dedicated strict change only. No older suite, bad runtime input, external linker or release assertion.

## Independent output

The active input sequence is a prefix of [-2147483648, -1, 42, 2147483647]. The independent clipped values are [-7, -1, 11, 123], or f9ffffff, ffffffff, 0b000000 and 7b000000 in little endian. Each row is the appropriate prefix with sentinels aa/bb. Inactive loads are checked separately for all-zero lanes; count zero is also tested on an empty buffer. The arithmetic never changes how the input buffer or its a7/e3 sentinels are stored.

Expected raw stdout: 105 bytes / 5 LF lines, SHA-256 F6E860F5FDE1AB942ED92975BAEBE0634635AB8195D66B1782E6FCBADE158C59.

    aabb
    aaf9ffffffbb
    aaf9ffffffffffffffbb
    aaf9ffffffffffffff0b000000bb
    aaf9ffffffffffffff0b0000007b000000bb

No current claim about throughput, hidden hardware or ABI state, unchecked I/O, other architectures, or completion of a PLAN P0 row.
