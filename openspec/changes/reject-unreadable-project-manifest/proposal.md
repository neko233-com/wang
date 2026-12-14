## Why

Direct-file project discovery currently discards errors from a discovered `wang.toml`. A malformed or temporarily unreadable restrictive configuration becomes an unrestricted synthetic project, which can even hot-reload if the installed policy is open.

## What Changes

- Distinguish a missing manifest directory entry from discovered/read/parse failures in both local discovery modes.
- Preserve the scope of the existing directory and ancestor searches, and keep the previous source-watch generation on discovery failure.

## Capabilities

### Modified Capabilities
- `module-gating`: local manifest discovery is part of the authorization boundary.

## Impact

Local `Project::discover`, Windows regressions and documentation. No new search paths, schema, registry access or archive behavior.
