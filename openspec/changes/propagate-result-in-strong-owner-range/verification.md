# Windows compiler verification: Result cleanup in a strong-owner range

The tested product is `cd507fb11ea92d843ca0dc75ce8d39b0e05121ef`
(tree `c7f910fd3b3d530f593e2dde5a9185e0a7500410`), directly on
`92e9593854bf1de7bd42e1b47c36dd4687103c20`. The subsequent two
commits changed only the structural test. The emitter, runtime,
production proof and healthy fixture did not change between runs.

## Measured Windows x64 checks

The first preflight stopped before creating a compiler Job: the
public Log C source was LF while the candidate and earlier stock
producer stored CRLF. The Git blob was identical in all three,
and only replacing the exact candidate's 679 CRLF line endings
gave byte-identical public LF. The corrected guard pins both raw
hashes, the unchanged Git blob, every other input, and the same
four stock objects. This was not a test attempt.

The **first actual three-case run** passed **2 of 3**. It admitted
the one closed signed int64 range site, preserved the older
non-loop case, and declined the other loop shapes, the extra
site and the unproved callee. The CLIF test reached its global
count and failed: it had omitted the longstanding distinct
range-entry cancellation return and its outer-owner cleanup.
Cargo PID 88784 exited 101 in 26.779 seconds.

Test-only child `133402ea906242a9aac804dc2eefdf8e860835b7` (tree
`27e4d69c123724f68357569873181160cb344239`) identified that actual
poll, cancellation successor and one departing outer owner.
Its **single exact retest passed 0 of 1** because the test
incorrectly expected a scalar I64 cancellation return. The
actual checked `Result<int64, int32>` uses its existing
private I32X4 carrier. Cargo PID 62160 exited 101 in 8.334 seconds;
the two earlier passing cases were not rerun.

The next test-only child `3afe5309846e0dacfc6276f2553a4c6d26bf0d98`
(tree `7d877bf971e804c6e2c67979ac23acdf0ef1710e`) obtains the carrier
from the checked result layout and verifies the actual typed
default vector as a splat of I32 zero. The **one exact retest passed
1 of 1**, with 124 filtered out. Cargo PID 131120 exited 0 in
8.030 seconds. This is split evidence (2/3, 0/1, 1/1), not a
three-case all-green run. All three actual jobs were enrolled
before execution, reached both EOFs and naturally drained to
Active=0 without forced cleanup.

The actual ordinary native compiler CLIF shows one static helper
call. The Err successor releases the iteration owner and current
replacement and returns without the latch. Ok reaches the latch
after cleaning only the current iteration owner; the range's
false edge reaches the natural outer-owner cleanup (its loop join
can carry the initial or replacement value). The existing
range-entry cancel check remains a separate true-entry edge
before any iteration owner exists; it releases only the incoming
outer owner before its own typed default return. These are compiler
structure assertions, not runtime cancellation or failure tests.

| Evidence | SHA-256 |
| --- | --- |
| Preflight-only record | `381263875E789FA88A10AFB275D0E1FD0ABC9B499D60CB1D2EFEB7187AADFF64` |
| First three-case actual Job | `B51760DF581DE0A0392CB38C2BA9D660CC21AFFD846F48D1CFB7283A7072CD48` |
| First actual Job stdout | `F3B74054D2C1EE4EF9103B915FD1FF01CB0F57F9DF90E6996E149CAE9C8F36E1` |
| First actual Job stderr | `A7A62CC5678F099F952F7D00A4C3AB28F2564CF47C7E580003BD095562A1784C` |
| First actual test artifacts | `2BA109781E23FFF1F2DF9F8FEDEB41EDF95C0DF8E44A8406FD140C89450C603A` |
| First test executable | `DC7106A36893FAC06A5CA8D1DDC890AD80A1EE411707D6CBB18181984AEF9872` |
| Second, exact failed Job | `06615D438BAF68C51D9C600F0D2AD286D6304074C56B7D621E7A35130AA86604` |
| Second Job stdout | `D5CC4207355CA2F03C180DAA4D6981CD5D65EB7D54E1D584BA138F198473B1C8` |
| Second Job stderr | `9A1AAAA0B46B064C286D7B241AC4DCEC05BD4498991E0F849F91A671847F566A` |
| Second actual test artifacts | `89F54CC66E1E9C41FE397D4B7705CC82A494557C96660F873608E17FB2C0AB4C` |
| Second test executable | `40F824E7440A2DB3CDCCF7C29178125CA8E7AC48CB049846C854D5C87AE1AC81` |
| Last, exact passing Job | `3C4FE3A3545A71919EDD54BB443F06060FB8434BC91A4D6408673DFECAF73833` |
| Last Job stdout | `44A5B855D86F3236CB0900F9AD99BEF4009DE359AFC4788472899E3DF1865066` |
| Last Job stderr | `087F99AF2237E5824FC82E574965FC9DCD975B5BE08625B92B6E5C5C32C78AD6` |
| Last actual test artifacts | `0521237BC4698DC48C16DF4238019E2DBAE555BD415D314EE84CAAA0A47C3ECA` |
| Last actual test executable | `67D0E786E3DACAEB2E5FF58A202821F4AF111F85CE2AEA88BEF8404170860E74` |
| Actual depfile (unchanged across the three units) | `C04CFDE83A5B19B9CE37B6EC8A693288C8D502BF6B933DFBF79504F25CB80427` |
| Exact passing receipt | `77255CF21CE327C5F537C6354AB8F81AC45D75AA125E96B5CCB85BBF16AB2F89` |

## Planned consumer evidence

The healthy `tests/fixtures/range-result-local-strong.wang` fixture
is 1,104 bytes (SHA-256
`76DB65BA8B352EB20DFC77B9078ED1DE1766CB47D47A23B1F6CF391216060642`).
Its planned source interpreter, isolated source-absent ABI 2
archive, and directly executed default AMD64 PE runs check a
three-iteration Ok, a recoverable Err on the second iteration,
and an empty range. Expected output is 34 LF-terminated bytes
`range result owner cleanup passed\n` (SHA-256
`2A0C19973EE0E8A7160C57E133AEBFBC4B52BB376F5192F2E542ED4120DBAAAE`).
No Wang program was run by these tests. No CLI build, native
link or strict spec check was run in this verification. The proof
does not cover nested ranges, while, other widths in the new
path, ownership escape, Hosted or worker execution, or full
error or lifetime contract closure.

## W72 integrated verification

The shared Windows x64 MSVC CLI from `1d6cef46390477976e74488efe716dc2f54c09f4`
ran the healthy source, built and ran a real ABI 2 with no source files
in the consumer directory, and built and ran a real no-plugin, self-linked
AMD64 PE. All three paths printed exactly the same 34-byte expected output
(SHA-256 `2A0C19973EE0E8A7160C57E133AEBFBC4B52BB376F5192F2E542ED4120DBAAAE`).
The archive has exactly one checked source and no linked archives or
required capabilities. The cold route wrote only its normal installation
notice to stderr. Five consumer steps and one dedicated strict check
returned zero, drained both streams and ended with zero Job members
naturally. The canonical ownership-memory spec was checked separately.

Actual ABI 2: `1A804C9B5FCAA1167E8AEA43A569ABC13DFC4E6343BD0C8ED2911C0324E55356`.
Actual PE: `E152C53D193B98FF2DE9C987EF70B437DA141B335DF3AD0478F96CF9345FBD4A`.
Consumer receipt: `4765303C0E751C0404A32AA8C4A62F59EE6856C04A8CE20BF0DD9F319BF4EE95`.
The existing compiler test receipts remain independent; this healthy
consumer does not execute rejected shapes or establish runtime cancellation
of arbitrary loops.
