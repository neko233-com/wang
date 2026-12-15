## Why

A game rules owner should publish its new checked code and its read-only
balance snapshot together. Previously the verified Rust host could pin
code, but a caller had to avoid pairing it with the wrong configuration.

## What Changes

- Add an explicit configured Rust host entry for one stable service.
- Check its WNGR1 configuration separately and copy only mapped scalar
  IDs into the existing one-use request.
- Stage and commit both inputs at the owner boundary. Keep existing
  requests and default host, archive and C behavior unchanged.

## Capabilities

- Modified: `hot-reload-modules`.
