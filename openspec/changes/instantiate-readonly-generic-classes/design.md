## Decisions

The source class reserves a nominal declaration and its bare GenericSlot
but no executable erased methods. Its certificate proves one readonly T
field and zero or one bare getter, with no custom annotations,
or interface dispatch. A constructor type-checks the value before
substituting one supported concrete bool, integer, float or string.
Check the synthetic method as an ordinary body with fresh expression IDs.

Use the qualified class and the exact concrete type as a reusable key,
at most 64. Retain the existing object allocation, typed field plan,
direct method IR and class receiver carrier. The runtime value remains a
class reference, not an inline value struct. Getter ABI uses its actual
return type. Synthetic definitions aren't reflection constructors,
source symbol rows, stable IDs or exported native functions.

Local aliases must preserve nominal instance type. Explicit source types,
casts, mixed instance assignment, aggregate or Any escape, async/global
construction, and dynamic/effectful class entry have no erased fallback.
Unsupported unused declarations cannot produce a type or executable body.
