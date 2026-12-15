## Context

The field's checked type contains its true element key. A structural hash can identify compatible shapes, never a declaration. A four-word register is not a four-element allowance.

## Decisions

- Resolve a nominal element along the same recursion path as a nested field. Include the child's own padding in its stride and permit only recursively POD children. No anonymous multidimensional array spelling.
- Resolve a register interval for the field; convert each literal element index to a checked subinterval before entering either backend. A field with stride eight bytes uses two lanes per element. Narrow unsigned computations retain their own width until packing.
- Group fixed fields by count and child shape for hashing, retaining the original scalar fingerprints. Keep declaration-order construction, left-to-right array expressions and one receiver evaluation. Reuse record and uint64 projection, including zeroed unused words on extraction.
- No dynamic/heap fallback. A fixed field is not a standalone array, an address, an owner, an exported payload, a suspendable one, or a new storage permission. A source archive must pass the same checker when reopened. The existing three editor syntaxes need no new grammar.

## Risks

Unaligned, too-wide, recursive, non-POD and nominally unrelated values must be rejected before execution. Tests must inspect both stride and execution, including high bits, nested projection, padding, missing provenance and same-shaped unrelated definitions.
