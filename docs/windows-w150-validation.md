# W150: four Windows x64 directions, five focused cases

Foshan built the exact checked code `88769ba133900430d97731cd383013d942c7d042`
(tree `227fa7fad91fd91aa0147953233a83c6fed2c07c`) in one normal offline Cargo
compile. The 39.904 s receipt includes the single scoped retirement of an
identified compiler telemetry helper after Cargo exited 0 and its streams
closed. The compile Job ended empty; no C toolchain rebuild or stock CLI ran.

| Direction | Focused assertion | Process ID | Resume to OS exit |
| --- | --- | ---: | ---: |
| Ordinary Join | The child Join inspects real caller-owned values at the wait, after operand work; the clean copy and pure same-stack controls pass. | 10224 | 149.373 ms |
| Ordinary task error close | Original timer reactor and worker pool retire naturally; an idle-but-held reactor cannot be reported as retired. The first diagnostic is preserved. | 72472 | 60.181 ms |
| C Embed | Four explicitly sized input adapters preflight impossible extents and alignment while preserving existing null, empty and NUL conventions. | 45760 | 69.718 ms |
| Scalar Set, AOT | The normal Win64 Cranelift function uses typed, bounded, non-allocating membership checks; unsupported keys are refused. | 13840 | 49.564 ms |
| Scalar Set, VM | Boolean, integer and string equality covers order independence, aliasing, inequality and one-time evaluation. | 83248 | 34.802 ms |

The first four independent cases overlapped for 49.564 ms. The fifth began
after all four exited, respecting the four-process cap. One controller bound
the plan (84 ms) and ran both waves; intake to first resume was 2.877 s and
intake to last actual exit 3.608 s. All five exact jobs returned zero, with
both streams closed, empty stderr and naturally zero remaining processes.
No earlier group was replayed. The separate local Cargo duration is not
included in matrix timing.

The two strict OpenSpec scopes for caller roots and Embed passed. This is
one checked ordinary caller edge, not general stack or host continuation
support. The error-close fixture owns real original threads within the
harness, not a standalone stock CLI run. AOT evidence is normal lowering
structure only: no standalone Set PE was linked or executed. This is not
Windows sign-off or evidence for other platforms.

SHA-256 evidence: compilation
`28CE2315994F31B5A9692708195DFD3B9FE5454AD32E71863F70FFB0E711E2D0`;
matrix `F37485C6773B664831AE2C97B4541A1003F9731A81B5E226C7D083A68A94C72E`;
overlap `73F764016783ADEAE4A090AA3C825F11E304B570070D89F5EDE621D60B9FB208`;
strict `8471CAA77FEEC0C84C08FBB520AE94064A6C4AA8DFCD43731B99C7E2C85F575E`.
