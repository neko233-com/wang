## Decisions

The evaluator reads a resolved ordinary function and its single return
expression. It uses typed Call and Compute instructions, existing integer
arithmetic and the scalar value visible at each checked operand. Contextual
type changes beyond an exact matching scalar representation are not folded.
Fixed inline parameter slots and step/depth counters bound an attempt.
There is no host, VM instance, statement loop, source mutation, or global
access.

Only a proved `@Pure` root is attempted. Helpers may be unannotated but
must satisfy the same structural and type restrictions. `Unsupported`,
`StepLimit`, `DepthLimit` and a shared `NumericTrap` are distinct refusals.
Refusals record the checked expression span and module when known. Native
codegen ignores refusals as an optimization decision, compiling the
original call. It does not omit global-init, checked task, or module-pruned
paths, and the reachability and linking checks are unchanged.
