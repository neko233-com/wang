## Allocation and ownership

Keep each registry and all value data private to its engine. Only a monotonic 64-bit token sequence is shared within the loaded library. Allocation uses one relaxed atomic update; maps never look up another engine's values. Reserve zero, never wrap, refuse exhaustion via the existing Unknown status and do not publish a token on failure.

Do not make runtime pointers safe after shutdown, change thread-affinity or callback behavior, or keep state globally. Value tokens may not be moved across processes/library images or persisted; callers cannot infer an engine, length or sequence from their numeric representation.

## Regression

One Windows C host links against the baseline/updated DLL. Two valid engines both produce a list result. A stale cross-engine host operation must fail without modifying outputs or either engine. Ownership then stays invalid across shutdown and reinit; both actual owners continue to work.
