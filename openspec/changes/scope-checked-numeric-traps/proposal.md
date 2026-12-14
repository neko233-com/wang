## Why

The same checked integer divide-by-zero in an opt-in fallible worker currently reports a non-terminal coroutine error in the VM and kills the containing executable in Cranelift. The existing checked failure edge already handles explicit Wang Panic and can carry the two shared NumericTrap cases without introducing a new runtime mechanism.

## Scope

Own the checked VM numeric operation and Cranelift numeric guard edges. Recover integer division/remainder by zero and NaN ordered comparisons only for the currently running checked fallible task. Preserve ordinary and test-harness failures, effects, source evaluation order, the NaN rule itself, worker cancellation and supported ownership cleanup. No parser, C runtime, task scheduling or Call ABI changes.
