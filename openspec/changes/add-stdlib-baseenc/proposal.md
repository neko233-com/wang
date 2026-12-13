## Why

A binary inventory identifier may not be UTF-8. The existing Crypto helpers decode Base64 to text and cannot carry arbitrary bytes or enforce a URL or Base32 alphabet.

## What Changes

Add an opt-in pure Wang byte codec with bounded windows, strict diagnostics and a label/link example. Keep the existing Crypto API unchanged.

## Capabilities

### New Capabilities

- `stdlib-baseenc`: canonical Base32 and Base64 with explicit padding and decoded size limits

## Impact

Embedded package registry, catalog, policy and archive tests, Wang examples and library documentation. No new compiler primitive or runtime linkage.
