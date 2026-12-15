## Context

Checked read and write windows already constrain their consumer. An ordinary
raw `View` or `Sub` has no such lease. A list of declared locals at an
`await` would miss arguments and receivers kept live by evaluation order.
The existing continuation layouts cover selected resumable graphs only.

## Goals / Non-Goals

Prevent directly typed raw view values in an async body. This is not a
general borrow checker, a ban on synchronous raw views, or a proof for
already-erased values, nested fields, container contents or captures hidden
by another type. Do not change byte storage, ownership mode or ABI.

## Decisions

Check resolved free function and method signatures, even for unused
declarations. Inspect both the direct expression type and its contextual
target in async bodies before coercion, including an expression about to
be erased. Reject temporary direct values even without an await, rather
than infer lifetime from statement position. Use the original annotation
or expression span. Do not assign special meaning to the spelling of
a user function or method.

## Risks / Trade-offs

This intentionally rejects some short-lived raw views. Keep the raw work
inside a synchronous helper and return a scalar, or use a byte copy.
More permissive rules require proven lifetimes, not a syntactic search for
a later await.
