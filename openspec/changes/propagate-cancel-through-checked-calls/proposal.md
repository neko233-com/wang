## Why

A task cancelled during a blocking receive in a Wang helper can return a placeholder into its caller. The VM unwinds, but Cranelift can continue evaluating later operands and execute the final call.

## What Changes

Propagate caller cancellation on direct Wang return edges in the checked fallible closure, before using the result or evaluating another operand. No unchecked dynamic or foreign unwinding is added.
