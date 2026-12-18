# Windows x64 SIMD128: ordinary default-path acceptance

Foshan / Windows x64 MSVC, frozen source
`54db60237efa31cbb37dd98046324cad934a2793`. One affected bank passed:
22 recorded roles, 44 verified stream captures, 69.207 s total. All owned
jobs finished naturally with physical EOF on both streams and no active
processes remaining. The original checkout was clean; known owned scratch
and generated artifacts were retired. The bounded bank receipt SHA-256 is
`8707DAAE3D7AC9C0B5A1273594326FDA5662ECC229DC1BC0C5BB48DD5CDFA4D7`.
These are scoped local results, not a Windows platform or release sign-off.

| Gate | Actual result |
|---|---|
| Checked ingress and VM failure | Two exact Core selectors, both 1/1, from one held freshly built harness. The invalid full/tail write and ordered-NaN probes do not reach their suffix. The Core VM separately verifies that the original 16-byte owned buffer stays unchanged. |
| Identity and layout | The stock CLI reports distinct int32x4 and float32x4 type/element IDs, the same shape hash, 16-byte logical size and alignment, and lane offsets 0/4/8/12. Logical layout is separate from byte-granular/unaligned buffer access. |
| Authored native kernels | One exact Win64 AOT selector passed 1/1 against actual emitted AMD64 code: concrete 128-bit registers, no helper/allocator call or boxed carrier in the checked kernels, and the full store is reached only after its bounds guard. This is not a whole-application allocation or register-spill claim. |
| Actual ordinary executions | Source VM, a separately opened ABI2 Server archive without loose source/config/sidecar (five sources remain embedded), and an independent no-plugin Win64 PE all passed the same aligned/unaligned and tail 0–4 canaries, lane/mask/order, signed wrapping, widening-before-sum, raw binary32 payload transport, specified NaN/rounding and ordered reductions. Each returned 0 and emitted exactly `simd windows contract: ok` + LF (26 bytes, SHA-256 `F19A1018BFA330B1AE57B22E5F8915F59E4B54FC04F4DB1B4305ED975E8B87C8`). |
| Bounded refusal | The three actual paths each refused `full-window`, `tail-window` and `ordered-nan`, nine runs total: exit 1, zero stdout, respectively `Simd.Store: byte range out of bounds`, `Simd.StoreFloat32Tail: byte range out of bounds` and `cannot compare NaN`. The ordinary cold archive notice was a separate 63-byte stderr prefix. A fatal native exit alone does not prove retained memory; the independent Core state and native no-write guard are separate evidence. |
| Local strict scope | `verify-ordinary-win64-simd` only, strict validator returned 0 with its exact 45-byte success line, SHA-256 `62A9D3CF0832A3808E43875BF7029DA49FB9322FE662ADF0E8990928907C77C2`. No global spec run. |

## Bound inputs and observed artifacts

| Input or output | Bytes | SHA-256 |
|---|---:|---|
| Admitted SIMD Wang source fixture | 7,440 | `220DDC02A923D9D6EF529011132693116A58A817BC772F2587126991088D5A91` |
| Held stock Wang CLI | 44,985,344 | `E846AE91DFA800CC999E8F4D33DE7669518DE124D734463286345FC894840BFD` |
| ABI2 Server archive | 45,375 | `3F66706FB092045D5EB6F6C41A94F216C4F71646DCB4139E05ED0879FA89C7BE` |
| Native AMD64 PE | 51,712 | `807D971FE9EBB588124F7B645FBCCBFAE4A5840AB77E2598CBE803226653DEF5` |
| Authored AMD64 COFF | 29,144 | `B9C95C2DFDE853653592D9C4811A8B27C45F38A68CCAEDBCF58784FF4B4061B4` |
| Win64 runtime FS asset | 191,964 | `D5FD83F6D16115CF9E89855F6D8BBEF1FC731A76BC0C47DC0169B4C82F67B1FB` |
| Win64 runtime Types asset | 416,135 | `2C229A1FA28C0B69B2A97D5EE11F5A3E7FF208AA363A4BF3839586E1374C76F7` |
| Win64 runtime Sync asset | 33,918 | `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942` |
| Win64 runtime Log asset | 52,457 | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |

Coverage is the already admitted default ordinary synchronous `int32x4`
and `float32x4` Windows path. The explicitly canonical arithmetic form,
not general floating operations, carries the canonical NaN rule. Raw
transport preserves bits. Expanded vectors, other architectures or
platforms, changed FP environment, ABI/FFI or task escape, and whole-app
zero allocation remain outside this evidence.
