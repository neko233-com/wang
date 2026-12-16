## Decision

Keep implementation names unchanged for the checker and retain their parsed name-token spans for the editor. Look up only an unqualified interface in the existing module type namespace. For ordinary interface signatures visit their type references, not their parameter declarations. Unresolved qualifiers and method generic headers remain conservative.

The editor still receives exactly one source buffer, does not load imports and converts positions from the original buffer to absolute UTF-16 units.
