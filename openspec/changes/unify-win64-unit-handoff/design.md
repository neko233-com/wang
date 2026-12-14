## Context

Each checked parent enters from a particular launch and named worker reference, not merely from an ordinary callable address. Both LaunchScoped and LaunchWith may authorize the same parent through distinct mutually exclusive expressions. The fresh capacity-one transport carries only a status handle.

## Goals / Non-Goals

Preserve the existing caller linkage and cancellation semantics, including LaunchWith's unlinked root and linked observer. Do not make arbitrary Channel<Task> messages, token sources, callbacks or three-slot owner workers valid. No new public launcher or additional scheduler.

## Decisions

- Keep one private tag, -1, for allocation and dispatch. A tagged allocator reserves the full FsScopeContext, not the ordinary five-word block. Win64 offsets: tag 0, captures 8/16/24/32, roles 40, token 48, bound child 56 and cleanup-only flag 64. All fields are eight bytes. Untagged count, capture and caller-token paths are unchanged. Old private three-slot descriptors do not pass this guard.
- Roles use one-based indices into the captures: target, transport, effects and optional owner at bit shifts 0, 3, 6 and 9. Bit 12 requires the separately evaluated real token. Reject unknown bits, repeated or missing roles, missing handles, nonzero undeclared slots, incompatible token mode, reused channels and malformed child widths.
- Authenticate the actual launch and token operand before argument evaluation, even on thunk reuse. Inline Send evaluates its receiver first. A bound child is evaluated once before the receiver; the exact local operand ID must match that start. No nominal outcome or worker capability escapes.
- Reuse bit 44 as an admission guard only. The two-slot observer requires Task and channel. The three-slot observer requires the same registered Task, the parent's retained Arc and the certified output channel. Do not treat a normal three-slot route as authority. Keep the existing capacity failure handle and one-shot Send.
- Reserve the tagged context before retaining the parent Arc. On dispatch rejection the caller releases that retain. After successful dispatch the generated thunk releases it, including a pre-entry cancellation or explicit TLS-failure drop path. The child independently releases its capture on rejected registration or the existing release callback after transfer. Failed publication revokes only the unreported child and closes the certified handoff.

## Risks / Trade-offs

Rebuild and revert the compiler and embedded object together. This private context is not compatible with the preceding private C1 object in isolation. The probe tests the real allocator, ownership operations and scheduler with substitute thunks; it is not generated-code parity evidence.

## Ownership

Native lane: `crates/wang-aot/src/{lib.rs,runtime.c,typed_scope.rs,typed_unit.rs}`, shared native fixture `crates/wang-aot/tests/fixtures/windows_unit_scope.c` and this change. Checker owns `typed_unit_exercise_scope.wang.txt` and the shared proof. Integration owns the rebuilt COFF, VM and actual PE receipts.
