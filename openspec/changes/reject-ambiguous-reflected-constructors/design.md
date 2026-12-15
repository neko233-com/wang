## Decision

Filter the same declarations as the class metadata table: exact name, not a value struct, not a generated specialization. A template counts as a declaration. Compare checked keys within this project, not display names, layouts or module traversal order. A repeated reference to one key is not a second declaration. This requires one scan and no sorted candidate list.

If no class matches, preserve the value-only or unknown result. If distinct keys match, stop before proving any default. Only a unique declaration reaches the concrete-class and required-field checks. Literal calls report the argument span. Dynamic VM names use the same resolver; native construction still requires a known name.

## Boundaries

The checker and `reflection/constructor.rs` own this rule. This change does not alter read-only metadata selection, add module-qualified reflection strings, export internal keys, rehydrate arbitrary generic instances or change casts. The fixture uses ordinary qualified constructors for both colliding classes and reflects only the unique one. No ambiguous program is run.
