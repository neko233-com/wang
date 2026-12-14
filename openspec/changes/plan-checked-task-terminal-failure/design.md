# Checked task failure convergence [planned]

## Current boundary

The Windows VM's ordinary worker logs its body diagnostic, then its scheduler
finish guard retires the task. It does not mark that ordinary diagnostic as a
Failed outcome. The standalone Win64 MSVC PE's ordinary language panic and
assertion use the existing process failure hook; the observing caller does not
run. Neither result is the desired shared language contract. See the six measured
comparisons in [verification](verification.md).

The class of errors covered by `Task.LaunchFallible` is already documented. Its
checked synchronous closure has explicit failure-return and cleanup edges; a
failure is recorded, later work is skipped, and the caller can observe the
published Failed result. This is not the same as catching arbitrary native
exceptions or a host-language panic.

## Proposed implementation order

1. Start with explicitly checked, named synchronous Wang functions and the
   ordinary language operations already proved for the opt-in. Identify the
   actual resolved calls, operand order and initialized owners for each supported
   path. For the first extension, prove direct `Panic` and the core assertions,
   including a checked helper, before considering broader errors. Unproven
   foreign, dynamic, callback or unsupported ownership edges must not enter the
   new checked path. Do not silently broaden ordinary checking as part of this
   documentation change.
2. Keep **linkage** (unlinked versus scoped), **cancellation** and **checked
   failure** independent. A checked failure alone must not make an unlinked
   child a scoped child, send cancellation to a sibling, or convert a failure to
   cancellation. Reuse the existing task record and parent accounting; retain
   the existing precedence and immutable terminal publication rules. A future
   checked unlinked recovery path must not select the scoped native fork merely
   to enable the failure edge.
3. Emit the cleanup edge before publishing the terminal result. Stop evaluation
   at the first failure, skip later operands and statements, and clean only
   initialized owners once. Then publish Failed once with one diagnostic and
   retire the same task's scheduling work. A surviving caller's Join returns
   false and IsFailed is true; a standalone PE must reach the observing caller,
   not merely substitute a process exit code. Prove the same path in the VM and
   default PE before changing the behavior of any supported ordinary launch.
4. Preserve the current process failure entry and native test harness semantics
   for calls outside the proved path. Invocation admission, capture ownership
   transfer and record retirement remain separate
   [milestones](../design-owned-task-invocation-handoff/design.md); do not use
   this failure change to enable new releases or an alternate Task ABI.

## Proof required before promotion

Use ordinary supported Wang entry programs and require exact effect order, one
diagnostic, no post-error worker continuation, and a live observer on both
backends. Include success, direct error, error through a checked helper before
a later operand, and cancellation as distinct outcomes. For scope behavior,
compare an unlinked child (no parent aggregate) and a checked linked child
(aggregate failure, no sibling cancellation) with explicit handshakes. Prove
initialized owner cleanup with a stable observation after Join, not a racy
in-flight owner count. Verify that a root non-task failure and the existing
native test harness did not acquire the checked worker behavior. Do not infer
hosted, other platform, or arbitrary error recovery from the Windows proof.
