## Design

Keep runtime identifiers, hot module matching and archive links independent. Query only actual source inputs using the ordinary checker and a strictly non-mutating dependency resolver. Pin installed declared origin and commit, reject ambiguous lock rows, and verify source bytes against the locked object.

Explicit IDs are scoped to a versioned checked package binding, canonical module and declaration kind. Use a deterministic length-prefixed UTF-8 SHA-256 tuple and refuse conflicting physical module ownership. Preserve legacy query shape and hot semantics. Old archives do not carry trustworthy provenance and receive a diagnostic, not an invented ID.

Owned files: new identity query/core lock helper, loader read-only mode, opt-in manifest field, additive CLI command and source/lock regressions.
