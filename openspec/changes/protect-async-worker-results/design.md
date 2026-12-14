## Context

The existing call IR already records qualified function identity and ordered operands. The type of the whole expression is not a substitute for its declared body result: an `int32` expression can have an `int64` context.

## Goals / Non-Goals

- Distinguish synchronous, async unit and async value calls before a result is erased.
- Do not enable a partial `Task<T>`, change the ordinary synchronous evaluator or add an experimental launch API.

## Decisions

- Derive the borrowed result from the resolved declaration; retain the shared call's operands. Never infer a worker from its short name or from the receiving local.
- Reject non-void async references before constructing an ordinary function type. Check detached calls and evaluated launch targets through the resolved call. The existing resumable target checks its own signature so it preserves its unit-only error and body proof.

## Risks / Trade-offs

Code using an async function as a callback now needs an explicit synchronous function when synchronous behavior was intended. This is a source compatibility restriction, not a claim that the future scheduler, typed outcome or ABI is ready.
