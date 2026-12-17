## Why

A repository can contain multiple products with shared local packages.
A caller needs to type-check one declared product without traversing every
other member's source or falling back to ordinary ambient dependency lookup.

## What Changes

- Select one exact explicit workspace entry with `check --workspace-member`.
- Reuse existing owned local graph/loader and normal checker and diagnostics.

## Capabilities

### New Capabilities

### Modified Capabilities

- `tooling-lsp`: an ordinary read-only selected-member check.

## Impact

No default check, test, run, editor session or acquisition behavior changes.
