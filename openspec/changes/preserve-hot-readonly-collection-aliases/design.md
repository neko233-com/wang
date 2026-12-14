## Context

The copy cache keys a retained object by its live address and both migration types. A read-only view is not a new allocation, yet its outer contract currently yields a second key. ReadOnlyList accepts both arrays and lists; a view visited first can also change an array into a list.

## Goals / Non-Goals

Use the runtime collection tag only to resolve its matching outer read-only contract. Keep the complete source and target type arguments, the address and all conversion checks. Do not equate different element contracts, erased views, or different backing kinds. No changes to normal assignment or the public mutability rules.

## Decisions

Use the same storage identity for key construction and staged conversion. Retain array tags for array-backed views. Preserve the existing bytes/JSON special case and insert only fully migrated objects. No second pass or global cache. A class with both field orders and separate equal-valued lists exercises traversal and address boundaries.

## Risks / Trade-offs

An address-only cache would skip a changed element check. Exercise rejection of an int item retained through a string view, plus a failed initializer after a staged write. Empty collections retain their existing compatibility rules. Distinct covariant contracts and arbitrary cross-kind conversions do not acquire new alias guarantees.
