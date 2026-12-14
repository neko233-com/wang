## Context

The existing inline Option and Result patterns carry explicit binding nodes. A named case binding is resolved later by the checker, which also verifies case ownership, the payload lane, arity and shadowing. A syntax-only call walk cannot make that distinction.

## Goals / Non-Goals

Use the actual checker result and preserve single-document, read-only behavior. Never resolve an import, run hooks or VM code, infer an unknown receiver, or modify a file. Imported documents and whole-project editor indexing are not covered.

## Decisions

- Gate a single in-memory check on a parsed buffer containing a match and a named payload enum but no imports. Pass a clone of that AST directly to the checker; no filesystem loader, second parse or retained checked program.
- Use the exact binding byte range supplied by `Res::PayloadPattern`, not expression numbering or a guessed name. Only keep the checked scalar type for the duration of indexing.
- Visit the case separately from its argument. Scope the binding to the guard and result, then drop it. An unresolved candidate hides its spelling from outer lookup instead of offering a false rename.
- Keep UTF-16 conversion in the common final pass. Reject renaming a checked binding to the discard token.

## Risks / Trade-offs

An incomplete or importing buffer may lack the proof needed to rename a binding. This is preferable to patching a different local or global. The extra check is restricted to eligible buffers; it is not a new persistent service or a performance claim.
