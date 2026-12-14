## Why

Current bounded scalar specialization rejects a free function with two type
parameters. Default erasure conflates them, even when one knows both input
types at a direct call. Preserve the existing ABI and checked body path
while admitting this explicit independent scalar case.

## Change

Infer two independently checked scalar types in declaration order and
specialize the ordinary free function with that complete tuple. Keep the
single-type method and forwarding restrictions, existing budgets, and
unmarked generic behavior. No Type variant, grammar, or aggregate ABI change.
