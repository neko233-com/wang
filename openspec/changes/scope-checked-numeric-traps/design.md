## Decisions

- Preserve the public integer arithmetic API and share its checked arithmetic path with the VM. Keep NumericTrap structured until the active VM chooses between ordinary failure and the existing scoped task Panic path; do not infer from a diagnostic string.
- The native guard in a statically checked frame attempts the existing dynamic task failure recorder using the trap's canonical message. A successful record uses the existing task-exit and cleanup edge. A refusal (e.g. direct invocation from main) takes the old failure route, including the native test harness replacement value.
- Both numeric operands finish in program order before the guard. No other failure kinds, task outcome transitions, effects, or temporary lifetimes enter this change.

## Evidence

Validate nested returning helpers/arguments, signed division and unsigned compound integer modulo, a float ordered comparison with runtime NaN, failure propagation to the parent, and Arc lifetime. Check ordinary code outside the runtime opt-in flag and failures from a legacy worker separately.
