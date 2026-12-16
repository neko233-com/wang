## Decision

Check the selected declaration's exact return type at each public entry. In eval, this belongs just after source checking and existing runtime-resource refusal, next to requested Bytes, before loading the program. In call, check after function, argument and output validation and just before body invocation.

No value tags, handles, callbacks, ABI layouts, or foreign pointer rules are changed. Exact type admission does not infer an erased result.
