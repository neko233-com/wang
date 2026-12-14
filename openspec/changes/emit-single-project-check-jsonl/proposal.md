## Why

The documented per-line output for single-project check cannot be read as JSONL today: the command emits diagnostic objects and then the generic text failure footer, while project/profile failures bypass the formatter entirely.

## What Changes

- Emit only established diagnostic rows to stderr on single-project `check --error-format json` failure.
- Encode locationless project/profile failures in the same legacy row shape, keeping nonzero exit and existing checker order.

## Capabilities

### Modified Capabilities

- `module-gating`: clarify the existing single-project check JSONL contract.

## Impact

The CLI check rendering boundary, narrow Windows regressions and documentation. Default text, workspace summaries, `check --json`, other CLI commands and archive/native/embed contracts are unchanged.
