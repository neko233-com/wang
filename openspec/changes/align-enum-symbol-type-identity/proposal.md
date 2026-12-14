## Why

A checked motion enum appeared as an integral enum in its own `wang symbols --json` row, but as a payload enum in the parameter and return types of the same source file. A tool joining declaration and use by type key could not identify the declaration.

## What Changes

Project the checked enum category into declaration type IDs. Preserve the symbol kind, symbol ID, module-qualified name, source span and query version.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: checked symbol declarations and references use the same nominal type key.

## Impact

Confined to the internal checked enum query, the CLI symbol projection and focused tests, and foundation documentation. No Wang source, ABI, stable provenance, VM, IR or AOT change.
