# Windows SIMD bounded verification

This matrix covers the existing ordinary synchronous `int32x4` and
`float32x4` language contract on Windows x64 MSVC. The required scope is
PLAN §2 `simd` and [foundation](../../docs/foundation.md): actual 128-bit
vectors, distinct type identities, lane order, alignment versus
byte-granular access, complete-window and tail checks, stated
NaN/rounding and reduction rules, and no implicit boxed carrier. This is
not all-platform SIMD, arbitrary FP-environment or ABI support, new
operations, no-allocation for an entire app, or a platform release gate.
No status changes until actual evidence is recorded.

| Part | Required observation |
|---|---|
| Checked type and logical layout | On the exact candidate CLI, query `wang layout main.wang --type int32x4` and `--type float32x4` without running it. Both: size/alignment 16, four lanes at 0/4/8/12; distinct type and element IDs, matching shape fingerprint. The source check rejects erased buffers/offsets, vector escape, nonliteral lanes and missing Simd authority. |
| Direct value transport | Exact local/argument/result vector slots and eager ordered inputs. Named structural test verifies the same fixture's arithmetic and integer reduction kernels: concrete Cranelift registers, packed operations, baseline AMD64 emitter, no helper/allocator calls or automatic boxing. This is not a stack-spill claim. Writable byte buffers, SoA columns and reporting are not part of that no-helper assertion. |
| Bytes | Same typed lanes at aligned-origin and unaligned logical offsets; bit-exact snapshot and raw binary32 sign/NaN payload copies, independent little-endian expected bytes, partial loads have zero suffix, all tails 0–4 preserve surrounding canaries. The full native store has one post-guard payload write using the original offset. Structurally rejected edges never enter it. |
| Numeric lanes and reductions | Exact signed wrapping, layout-independent mask/permutation/word ordering and widening-before-sum; binary32 signed zero, smallest subnormal, canonical NaN, underflow/ties and separate multiply/add; finite ordered lane comparison, whole-lane selection and the existing left-to-right float dot including a scalar tail. Ordinary noncanonical arithmetic retains its existing NaN-payload limits; only the explicitly canonical numeric form promises canonical raw NaN results. Raw transport does not canonicalize. |
| Bounded failures | Typed out-of-window full/tail stores and ordered NaN comparison reject before the suffix. In the VM the owned 16-byte global is still exactly `abcdefghijklmnop`. Native uses checked lowering with a shared non-writing full-store failure edge; a fatal PE exit alone does not establish retained post-failure memory state. |

Run exactly one locked offline build for the affected group. Select only:

- `-p wang-core --test simd_windows_contract -- full_simd_windows_require_concrete_inputs_without_widening_vector_escape --exact`
  and `ordinary_checked_simd_failures_preserve_owned_bytes_and_skip_suffix`
  in the same compiled harness;
- `-p wang-aot --lib -- simd::windows_contract::stock_windows_simd_contract_kernels_are_unboxed_and_the_full_store_is_guarded --exact` on plain x64 MSVC with no hosted compiler override.

From the same frozen CLI/approved stock runtime, use the exact same small
Wang fixture in the source VM, independently emitted ABI2 server archive
with no loose source or manifest, and actual no-plugins self-linked
Win64 PE in a separate source-free directory. Empty program arguments
should produce `simd windows contract: ok` and one LF, with rc0 and no
stderr except any ordinary cold-install notice. Use the same verified
artifacts for only the bounded probe arguments `full-window`,
`tail-window` and `ordered-nan`; require rc1 and empty stdout, with the
relevant diagnostic `Simd.Store: byte range out of bounds`,
`Simd.StoreFloat32Tail: byte range out of bounds` or
`cannot compare NaN`, respectively. Do not run any statically rejected
source example. Compare exact healthy output and normalized probe
diagnostics; retain raw per-route stderr and the ordinary cold notice.
Keep independent Jobs bounded with before-execution admission, exact
exit statuses, dual physical EOF and natural Active=0, then clean the
identified owned outputs. Reuse receipts for this one matrix, not old
slice results as substitutes for a new exact tree.

Never infer SIMD outside supported targets, across FFI/task/boxed slots,
under a modified FP environment, or for unordered general floating
reductions from this matrix. ARM64 and other target evidence remains
separate; this does not change PLAN checkboxes or overall percentage.
