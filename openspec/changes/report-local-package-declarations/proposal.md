## Why

The checked local graph shows only import edges. Agents cannot tell an absent manifest declaration from a declaration not selected in the current graph.

## What Changes

- Add an explicit, independently versioned declaration projection to the existing query.
- Distinguish declaration source kind from whether a checked edge selected a local target; never resolve unused inputs.

## Capabilities

### Modified Capabilities

- tooling-lsp: read-only local package declaration introspection.

## Impact

Normal and portable documents remain unchanged. No loader, manifest writes, network, Git, lock policy, or source diagnostic changes.
