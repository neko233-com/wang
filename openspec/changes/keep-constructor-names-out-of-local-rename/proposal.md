## Why

The single-buffer editor resolved a constructor name through lexical value lookup. A local or parameter shadowing the spelling of a class or struct could acquire the constructor token, although the compiler resolves that token as a type.

## What Changes

- Resolve an unqualified constructor token to the current module's type declaration, not a same-name local value.
- Keep ordinary references in constructor initializers and leave qualified external constructors unresolved.

## Capabilities

### Modified Capabilities

- tooling-lsp: namespace-correct constructor navigation and local rename groups.

## Impact

Single-buffer editor indexing only. No parser, compiler lookup, import loading, signatures, output format, or rename permission change.
