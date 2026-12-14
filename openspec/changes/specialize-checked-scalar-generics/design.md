## Decisions

A synchronous unannotated except for Specialize, ordinary Wang free function
may return a type-parameter input and branch on concrete bool inputs.
The checker verifies that it cannot call or recursively instantiate other
functions. Scope and syntax bounds limit the template scan.

The direct local/imported call path infers an exact supported scalar vector
(one entry), settles literals using normal typing, and builds a canonical
project-local key from the checked qualified definition and scalar type.
A cloned definition and fresh expression IDs go through the ordinary body
checker once per key. The original erased template is not a callable alternate
target. A 64-instance project budget rejects new expansions past the limit.

The VM uses ordinary direct invocation of the specialized body; Cranelift
uses its concrete types for the existing scalar convention and emits a
linkage-local symbol distinct from user symbols. Ordinary/stable symbol
queries and reflection omit clones; opt-in native object inspection can
observe their private machine symbols. No host, task or FnRef bypass exists.
