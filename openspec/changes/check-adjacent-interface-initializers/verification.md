# Focused verification plan

Pending, checker only. The in-memory source inputs are never evaluated.

- `cargo test --locked --offline -j 2 -p wang-core --test global_interface_store`
  checks the selected reader and call span, receiver-first rank, safe rebinding,
  a later different implementation, independent slots, lexical shadow,
  short circuit, a prior call and non-literal constructor or call operands.
- `openspec validate check-adjacent-interface-initializers --strict`
- `openspec validate language-core --type spec --strict`

This gate makes no claim about runtime execution, arbitrary dynamic effects,
other platforms or completion of the nullability contract.
