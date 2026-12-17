## Why

The Windows opt-in protected App lane proves authenticated activation and
reopen, but does not prove that a protected App can execute actual Wang entry
code after first install and hot replacement.

## What Changes

- Prepare a private first-install and hot-entry experiment under the
  existing authenticated durable owner and bounded memory-only VM.
- Prepare two exact Win64 fixture phases with independently pinned input
  ciphertexts, a retained hot slot and no new credentials or provider.

## Capabilities

### New Capabilities

### Modified Capabilities

- `distribution`: specify the finite protected entry experiment.

## Impact

Opt-in Windows x64 MSVC publisher archives, private only. No stock VM or
CLI, native ROLE/ON, public SDK, trusted storage service, enrolled restart
execution, or product sign-off changes.
