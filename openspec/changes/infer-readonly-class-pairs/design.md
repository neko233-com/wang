## Context

The existing one-field proof conflated field position with parameter ordinal. Reversing the declaration order of two fields makes these identities independent. A getter checked only after concrete substitution would incorrectly accept a cross-slot return whenever both arguments had the same type.

## Decisions

1. Require one or two unique fields and one distinct bare type parameter per field. Check the declared getter result slot against its exact `self.field` body before inference.
2. Resolve operands by field name and reject duplicate, missing or extra initializers. Use the existing scalar domain and literal settlement independently for each slot. Do not reorder the AST or evaluate arguments in the checker.
3. Include the concrete tuple in parameter order in both class and getter metadata. Keep the existing single-slot key spelling. Recheck each private getter with fresh expression IDs. Reuse the same 64-instance budget across arities.
4. Keep the class opaque. Existing `ConstructorPlan` reads initializers in field declaration order; both backends already use its indices. A (K, V) permutation changes the instance key but does not publish a new external layout.

## Risks and rollback

The two orderings must agree at the checked constructor, on cold source recheck, and at native field access. The fixture records both evaluation order and getter values. Reverting this change restores the one-field restriction; no runtime asset migration is required.
