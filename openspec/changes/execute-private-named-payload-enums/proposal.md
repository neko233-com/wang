## Why

An engine transition should carry a checked value, not an untyped tag and a manually paired integer. Existing nominal integer enums and Option/Result remain unchanged.

## Change

Support small same-module value enums with explicitly parenthesized unit or int32 cases, direct construction and exhaustive guarded matching. Same-module private synchronous calls can carry the value without erasure. The VM, rechecked archives and default Windows Cranelift PE consume the same checked nominal case.

No public ABI, containers, arbitrary payloads, equality, generics, ownership, Task, host transfer, persistence or reload schema.
