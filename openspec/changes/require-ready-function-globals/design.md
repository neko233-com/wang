## Context

Global types settle before synchronous bodies are checked. A helper can therefore have a correctly resolved global operand even though that slot is not ready at the time its caller runs. The VM prepopulates a function slot with a placeholder, not a callable value.

## Decision

Add only `Type::Fn(..)` to `requires_initializer` in `crates/wang-core/src/checker/initialization.rs`. The predicate gates both the early exit and recording of resolved global reads. Reuse declaration ranks, resolved call edges, lexical shadowing and short-circuit checks. A query evaluates its arguments even if callback invocation is skipped. Do not look through collection elements, invoke a stored function statically, or synthesize a default.

A direct reference before type inference still fails earlier. Changing the callback resolver or only checking at invocation would miss a copy, and treating every reference as a call would reject programs that only store a function.

## Scope and rollback

The companion test owns `crates/wang-core/tests/global_function_readiness.rs`; the user note belongs in the global initialization section of `docs/language-reference.md`. No syntax, editor token, archive format, runtime, native or hot-reload changes. Revert the change as a unit to restore the prior acceptance boundary. No completeness claim for indirect call effects.
