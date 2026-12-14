## Why

A native application can have two ordinary scripts with the same filename. The scalar host call currently mixes exact paths and basenames in one first-match scan, so a change in import order silently changes which script receives an ordinary call.

## Scope

Resolve the module used by the scalar `wang_embed_call` entry point. Preserve an empty entry selector, exact paths, optional `.wang`, and unique short names. Reject ambiguous unqualified selectors without changing the embedding ABI, archive, or Wang source import semantics.
