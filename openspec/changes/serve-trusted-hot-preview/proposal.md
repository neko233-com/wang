## Why

A local editor can use the core checked hot service only by embedding Rust today. Give a game preview tool a real, small executable worker that preserves a scalar score or balance across compatible source revisions without loading an archive or rotating a native DLL.

## What Changes

- Add explicitly opt-in `wang hot-session --trusted-stdio` for one owner and one synchronous in-memory service.
- Keep one installed VM and at most one consumable proposal. Call only stable checked service IDs with exact scalar channels.
- Add a worker-only checked graph ceiling. Leave the general TrustedSnapshot API, normal CLI, watch behavior, and C ABI untouched.

## Capabilities

- Modified: `hot-reload-modules`.

## Impact

One CLI command and the existing verified-session implementation, with no new Cargo dependencies. No archive/native hot replacement, language sandbox, general service daemon, or external project integration.