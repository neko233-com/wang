## Why

Editors and wrappers requesting JSON from a one-shot source run currently receive plaintext for some failures and plaintext footers for others.

## What Changes

- Emit the existing JSONL diagnostic records for source discovery, configuration, checking, initialization and runtime failures.
- Preserve normal stdout, explicit program exit codes and text output.
- Leave watch, archive and native test runner behavior independent.

## Capabilities

### Modified Capabilities

- `tooling-lsp`: additive source-run JSONL contract.

## Impact

Small source-only CLI path and regression tests. No editor servers, checker/effect logic, runtime, or target ABI changes.
