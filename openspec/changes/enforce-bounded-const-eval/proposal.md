## Why

Existing Cranelift scalar folding is opportunistic. Build and VM users cannot require compile-time evaluation with a source error instead of silently executing the original code at run time.

## What Changes

Reserve a bare `@ConstEval` on plain zero-argument scalar functions. Evaluate their checked single return expression under existing bounded call, memory and numerical rules, reporting the refusing source span. Store the checked result and use it in the existing VM and native return paths. Keep `@Pure` and opportunistic folding unchanged.

## Capabilities

### New Capabilities

- `const-eval`: enforced, bounded evaluation for the checked scalar subset.

## Impact

Core bounded evaluator, one checker post-check hook and table, and checked return emission in the VM and Cranelift. No AST or syntax, ABI, package format, pruning, plugin, ownership or task scheduler changes.
