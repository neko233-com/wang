## Decision

`void` describes a computation with no resulting value. It is not a valid array element, container type argument or callback result for `Map`. Check at the original source type or expression, before converting to a recovery type, an erased type or a wrapper. Preserve existing direct declaration, explicit type-mismatch and optional-family diagnostics. A checked function reference returning `void` is still a function value; only its result is absent.

The parser rewrites only the implicit script echo tail into a return whose span exactly equals the original expression span. It synthesizes a final entry `main` with the same span as its body. Require that exact final expression ID in the entry AST, not a path suffix or the name `main` alone. Ordinary return spans start at the `return` token, and explicit main reparses normally. No parser marker or serialized ABI is added.

## Boundaries

- Ordinary locals are initialized by grammar. A branch without a value or a potentially empty loop cannot prove a total return; fully initialized classes and fully covered matches remain the positive controls.
- A runtime value already typed `any`, a JSON null, an explicit pointer sentinel or an existing dynamic absence result is not a statically `void` computation. This check neither downcasts nor changes those runtime policies.
- Arbitrary optional payloads need a checked representation and layout for each permitted payload, a tag that cannot collide with real values, matched ownership transfer and cleanup on all return and guard edges, and compatible VM, native and storage operations. Existing scalar and local weak-upgrade forms do not prove those properties generally. No claim of a complete nullability contract, cross-platform pass or `T?` syntax.
- Scope: checker, type-system-generics, language reference, the focused checker cases and a Wang fixture. All negative programs are checked only.
