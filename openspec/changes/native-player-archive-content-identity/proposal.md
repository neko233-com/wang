## Why

A default bundled Win64 player stops noticing a real archive edit if its byte length and timestamp match the old version. A metadata-only touch does the opposite: it restarts the plugin entry and resets ordinary state even though the archive is identical.

## What Changes

Reuse the CLI content observer from `1ad21d2` in the native plugin watcher. Preserve the native archive consumer, VM transaction, one-shot loader, C ABI and bootstrap.

## Verification

Compare the same legitimate archives in real self-linked Win64 players. Verify a failed preserving replacement, recovery, one-shot behavior, and extracted-DLL cleanup.
