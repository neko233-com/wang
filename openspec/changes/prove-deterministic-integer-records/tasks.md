## 1. Deterministic signed integer results

- [x] 1.1 Define the checked value-result and signed-cast cases without widening parameter or other effect rules.
- [x] 1.2 Validate declarations, constructors, projections, initializer expressions, cast inputs and direct callees; add compiler-only refusal controls.
- [x] 1.3 Mark the existing Wang sampler and add a deterministic game consumer with an independent integer reference.

## 2. Focused Windows evidence

- [x] 2.1 Run the targeted Rust effect checks without executing rejected sources; verify the rebuilt CLI embeds the exact MINSTD source.
- [x] 2.2 Compare the consumer's three outputs with the independent reference. Keep the existing MINSTD tests and spawn example as scoped controls.
- [x] 2.3 Check formatting for the two touched Wang files and strict validation for this change and both specifications. Record the actual artifacts.

[Scoped Windows evidence](verification.md)
