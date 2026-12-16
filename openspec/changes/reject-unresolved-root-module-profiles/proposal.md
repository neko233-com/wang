## Why

The public checked filesystem build and watcher entry points that accept a `Project` can skip the CLI's profile validation. Policy helpers intentionally use a manifest's base rules when no applicable profile exists. At the application root, an explicit typo or rename should not silently grant those base permissions.

## What Changes

- Reject a requested root profile that the current project's manifest does not declare at shared filesystem loader admission, before reading locks, source files, dependencies, or using the parse cache.
- Preserve omitted profile behavior, named profile restrictions, and individual dependencies' existing inheritance from their own base policy.
- Keep existing CLI discovery/setup rejection routing; public checked loading paths report `E_MODULE_PROFILE` with the existing exact-name and available-profiles wording.

## Capabilities

### Modified Capabilities

- `module-gating`: application profile selection is fail-closed across ordinary, cached, and source-watch filesystem loading.

## Impact

No change to already-checked graphs, policy precedence, archive format, in-memory source maps, checker/VM dispatch, or platform-specific execution. A library caller relying on fallback for a misspelled explicit profile must instead omit the profile or select a declared one.
