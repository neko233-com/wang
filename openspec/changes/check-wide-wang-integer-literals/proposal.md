## Why

The lexer parsed all integer magnitudes into int64, rejecting valid high uint64 constants even when the destination was checked, and rejecting the language's documented signed minimum expression before reading its unary sign.

## What Changes

- Preserve source integer magnitudes up to uint64::MAX and keep signed default inference. Only a checked uint64 context accepts a large positive magnitude.
- Accept the exact signed-minimum literal, without accepting larger negative magnitudes as signed numbers.
- Both execution paths use the same checked bits; formatter spans and invalid diagnostics remain explicit.

## Capabilities

### Modified Capabilities

- `language-core`: preserve high integer magnitude until the checked type is known.

## Impact

Lexer/parser, additive integer AST leaf and numeric checker, shared integer constant IR, source reference and tests. No runtime layout, numeric ABI, Task or generic specialization changes.
