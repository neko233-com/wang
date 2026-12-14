## Why

VM and Cranelift independently reconstruct qualified global/enum and instance field reads after checking. Native class access separately searches for the field ordinal and its type; value access also resolves the layout independently of its source field. A shared executable field plan can use the checked owner and an explicit operand without a second resolver or cached reload identity.

## Scope

Concrete reads written with field syntax: reference classes, value structs, qualified globals and enum constants. Keep aliases, left-to-right effects, optimized value layout, module pruning and native unsupported cases. Do not change field writes, checker rules, parser, reflection, task cleanup or the IR query format.
