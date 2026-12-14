## Decision

Reuse the resolved Task-await instruction; build a continuation descriptor for the source await id and its Task-typed parameter ordinal. Ordinary evaluation never substitutes a result. A resume entry starts with its previously captured slots and substitutes exactly the checked Bool result at the descriptor's instruction.

The target's terminal result and waiter registration share a lock. The registration is owned by exactly one of target readiness or direct cancellation. A dormant frame does not queue or start an OS worker; wake-up returns to the normal scheduler (VM/hosted) or starts only a ready PE worker. Frame ownership, capture cleanup, terminal publication, and the drain ticket are separate stages in that order. This slice is unlinked and has no token or inherited dormant cancellation.

## Scope

Initial statement only, at most four known ABI-safe capture slots, at most one await, and a closed checked tail. Limit cross-runtime handles and unsupported targets explicitly; no implicit synchronous fallback. The remaining structured resumable graph, multi-await locals, full scopes and single-thread web execution remain out of scope.
