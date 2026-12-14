## Why

Native aliases and cross-compiler configuration were duplicated. The CLI could report the wrong selected setting or treat a configured path as proof of readiness.

## What Changes

- Use an AOT-owned native target registry for build aliases and CLI discovery.
- Report five active native platforms, with console reserved and Wasm separate.
- Add read-only versioned JSON that reports the selected setting name, not its value.

## Capabilities

### Modified Capabilities

- `build-profiles`: Share target catalog and actual linker selection.

## Impact

- Wang AOT, CLI, and cross-compilation documentation.
- No new platform implementation, SDK, hosted CI, or output wire change.