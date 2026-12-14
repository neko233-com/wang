## Decisions

- Field syntax yields one plan against the current checked project: static global/enum owner, or checked struct definition plus the receiver expression. Static qualifier syntax is not evaluated. No numeric module ID or field ordinal survives replacement of a checked project.
- An instance slot yields the declaration ordinal and type together. VM class objects still read by name without a redundant slot lookup. VM values use the checked word/type; Cranelift uses the same ordinal for classes, and the existing validated layout offset for values.
- The plan does not grant new storage operations. Keep original runtime getters, write lookup, global slots, representation and pruning checks. Opaque or unresolved reads stay rejected by normal checking; unsupported native value storage stays unsupported.
