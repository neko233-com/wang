## Why

The PowerShell installer currently skips checks if a release has no
checksum table. Release-driven selection of an already installed target
can also reach the switch before the checksum check.

## What Changes

- Require readable, same-release checksum metadata and the selected
  asset entry before either release-driven activation path.
- Compare actual downloaded bytes before extraction; keep explicit
  local rollback independent of a release lookup.
- Keep the repository's site source mirror byte-identical.

## Capabilities

- Modified: `distribution`.
