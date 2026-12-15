## Planned narrow gate

- `cargo test --locked --offline -j2 -p wang-core --test checked_binary32_fma`: four independent checks (exact binary32 results, special values and invalid internal carrier, ordered checked descriptor, statically refused wrong arity/width/policy).
- Windows x64 MSVC `cargo test --locked --offline -j2 -p wang-aot --lib fma32::tests::one_local_integer_helper_and_no_float_fma_imports`: one object-only assertion from the exact healthy fixture. It verifies one local definition for both emitted call sites and no fma/fmaf import; no external linker, C rebuild or generated program execution in this assertion. No assertion of machine instruction throughput.
- One default shared CLI from the final clean source, then use only its matching artifacts. Five bounded Jobs for `tests/checked-binary32-fma.test.wang`: source run, build-lib, build-bin, isolated source-free ABI 2 run, and true AMD64 self-linked Win64 PE execution. Each process needs separate output/error EOF, exit status and owned cleanup; preserve raw output. Do not execute any rejected source. Only expected cold banner is allowed.
- Strict OpenSpec scoped to `fuse-checked-binary32-multiply-add` and canonical `foundation` (once if shared with another change).

## Independent stdout oracle

Fourteen unsigned decimal words in LF encoding, 127 bytes, SHA-256 `45A818BA3CDDF98F123F8F60C8C02E4315873337EAFA97A30FD5651AF2682F49`. The class witness asserts the same three ordered one-time evaluations on each fused call, including the invalid numeric combination that produces a valid NaN result.

```text
2826960896
0
1069547521
1069547525
3217031169
2139095039
2139095040
0
2147483648
2
2147483648
2143289344
0
4609434221298057216
```

The first pair distinguishes fused cancellation from ordinary two-step rounding. The next three place a tiny addend on either side of an exact binary32 midpoint, where computing in binary64 first loses the deciding bit. The next pair distinguishes recovery from intermediate overflow. Remaining words cover underflow signs, nearest-even subnormals, signed zero and canonical NaN; the last widens the rounded binary32 result exactly to binary64. The fixture builds its inputs with the existing authorized `Math.Float32FromBits` and observes the words with `Math.Float32ToBits` or `Math.Float64ToBits`.

Not run at this source checkpoint. It does not claim whole-domain exhaustive enumeration, rates, non-Windows qualification, new effect support, or complete P0 numbers.

## Measured Windows x64 MSVC result

- **Independent exact source:** `3c5daa540d0d7bde9328f7840715e6ac4628965c`, tree `ecd5afdee79f57a0ba16e06048d7c89b2ba6ded5`. Core `checked_binary32_fma` ran exactly four tests: all passed. The separate Win64 object-only `fma32::tests::one_local_integer_helper_and_no_float_fma_imports` ran exactly once and passed. It compiled a healthy fixture to an object; it did not link or run a Wang program. Core PID 36504 and AOT PID 33844 exited 0, with both EOFs and natural Active=0 at exit, no forced cleanup. Their artifact-index SHA-256 values are `308332B6705EE55510E09E6D1B30FEC00C086D196113A2492DE814B73C1AA47C` and `BDDD6982AF672D194B1DA0A17FFBD915581233998A2A87ACF221867DA1990B64`, respectively.
- **Shared CLI:** combined source `7d9e833dc2f8ee740e81ae1a702f07e6f08c98b8`, tree `3a6f665b5cdac9916ca4472a3360381e8a0db8a8`; frozen CLI SHA-256 `8829E47324614D7ABA727C57D44429FEA19F79E82FD40A13A3B85B2E83BDC041`, aggregate dependency file `46B888B70517A51660BB8B6F6CE6618E138720C06825C5B479CD3B685649E261`, producer receipt `78B8F7DC222C6ED9693BB7EFD3C1CC3EB41058472DEB08A87EA66B7999C330D0`. Both Fma32 source modules were present in the frozen unit dependency evidence. No second CLI build was needed.
- **Actual paths:** source run, build-lib, isolated source-free ABI 2 run, default native build-bin, and execution of the resulting AMD64 PE all passed. Source, cold, and PE each returned the exact 127-byte stdout oracle above, including the fixture's checks for one left-to-right evaluation of each of the three operands. Only the cold run emitted the expected 63-byte archive banner (stderr SHA-256 `E7D3515F7FAA0A7FDF779314405B9E8243DB6045C2D9A13818F80EF279927825`); the other four had empty stderr. All five jobs and the dedicated change's strict validation exited 0, with both EOFs and natural Active=0 before cleanup, no force. The archive build, cold run and PE showed a transient Active=1 at exit or EOF before natural drain. These are reads of the actual owned Job counters, not claims about the identity of transient members.
- **Archive and native files:** the actual ABI 2 archive had one byte-identical `main.wang` entry, no loose source in its cold working directory, no links, and no declared wire capabilities. Resolved Math policy remains checked separately from wire declarations. Archive SHA-256 `7682D6143F8645D96788EC09E8089E3575748B8E6C1BD9854F40ED52433DDD3A`; archive pack `2DD31C9F6EB99E38E6C6052A517A0C1D0F98989A8E2662576F820FA6B5F3F892`. The actual 10,968-byte COFF SHA-256 `DED84E715E982E08F63C1FC1B6E8722A713C24149F70F9AA819E9AF31E6D51A9` contains exactly one `wang_local_fma32_exact_v1` definition (section 2, static storage class 3) and has no unresolved `fma` or `fmaf`. The actual 16,896-byte PE SHA-256 `49A410885ED9A3DCA10E799734675290A161CF3CD901487D4A0168A2C21E9049` imports eight functions from `kernel32.dll` only, with neither named host FMA nor delay imports. Native pack SHA-256 `556F54167A338C76C1695EE69D2788B36C1BF57C2E351DDA0F6803A509150409`.
- **Gate accounting:** consumer receipt index SHA-256 `B8A018E2FCACAF60F0CB2E8FB4C2169519DA133A015E63D834674666D6390F84`; dedicated strict index SHA-256 `2849E490549AF4BB9AEA3485374474F0CFEF544D3AC797612BFE0C5B2D163E81`. The first wrapper preflight failed because PowerShell's `R` alias selected `Invoke-History`. It launched zero Jobs and produced no product result. The alias-only correction left all six commands and predicates intact; this report covers the first actual run. The final shared canonical foundation check is accounted for separately, not repeated by this Fma32 consumer.

No statically refused Wang program was executed, and there is no claim of exhaustive floating-domain testing, throughput, Fma64/SIMD support, a changed deterministic/effect policy, or qualification on other platforms.
