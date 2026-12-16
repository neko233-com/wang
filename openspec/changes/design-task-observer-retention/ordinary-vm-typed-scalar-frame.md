# Owned checked non-adjacent typed scalar frame

Only the stock fresh-source Win64 command may detach a bounded scalar region
around one checked Int32 task await. The launch uses the original literal
argument and exact checked leaf. Between launch and await, immutable Int32
bindings may use checked literals, exact lexical reads and shared wrapping
addition/subtraction/multiplication. At await the frame copies only the explicit
union of pre-await slot reads required by the verified suffix, not the full
locals table. The result has its own empty slot filled once, only by the
original post-retirement typed subscription. Neither task handles nor stale
shadows are treated as scalar slots.

The continuation verifies bounded immutable Int32 stores and exactly returning
regions. It may return a scalar expression directly or branch on a checked Bool
literal/signed Int32 comparison, with a separately checked returning region for
each arm. Each branch has lexical storage; it cannot manufacture a join PC.
The verifier rebinds the original Arc, main, module, launch/await sites, per-region
instruction positions, input identities, live mask and result slot. It rejects
unproved shape and caps at 12 scalar slots, 96 expression roots and depth 8 in
each graph. No arbitrary calls, mutations, loops, traps, host effects or
exotic values are lowered into the detached frame. Existing source outside
this boundary stays on the prior VM route before any offer.

It uses the same fresh-source loader and eligibility checks and transfers only
the original scope, validated offer reservation and bounded one-worker pool.
It drops the whole VM before offering work. The process root still waits
synchronously, and the worker does not wait for the root continuation. On
worker failure/cancellation or admission refusal the suffix never executes;
error close and physical join retain the existing scoped rules. There is no
post-admission replay or fallback, generic task representation, archive
widening, native stack transform or external ABI change.

The one ignored stock proof uses WANG_TEST_TYPED_SCALAR_ROOT, a separately
provisioned, local empty non-reparse runner directory with no ancestor
wang.toml, and an exclusively created delete-on-close source <1 KiB at a time.
It covers wrapping, ordinary fallback, worker failure and live/dead slot
partitioning with a checked branch and suffix store. Its scoped test-only
counter watches the actual stock dispatch after the original VM drops.
No test or execution claim is made from these source changes.

The immutable code/storage proof lives in Core IR as CheckedScalarContinuation.
A native lowerer may inspect original checked launch/await identity, slot and PC
positions, verified scalar expressions and branch arms without acquiring a stock
source token, inventing a structural authority, or getting any producer/result
handle. The VM still checks its original Arc and exclusive source origin and
owns and consumes its scope and subscription. Native suspend/resume is unchanged.
