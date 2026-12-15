# Focused verification plan

Pending Windows verification. The fixtures use the source checker only; no
initializer or rejected input is executed.

- `cargo test --locked --offline -j 2 -p wang-core --test global_interface_parameters`
  checks repeated calls within one root and across roots in both orders,
  exact parameter position, selector and initiating span. Inspect reader
  notes, shadow restoration, imported identities and the mutable receiver
  reset before the required view exists.
- `openspec validate check-direct-initializer-receivers --strict`
- `openspec validate language-core --type spec --strict`

No inference about dynamic dispatch in general, parameter forwarding, VM
or native execution, or the entire nullability contract follows from this gate.
