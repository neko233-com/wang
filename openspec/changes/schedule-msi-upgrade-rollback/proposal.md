## Why

Implicit WiX major-upgrade scheduling removes the old MSI product before the new install transaction begins. A normal failure installing the replacement can then leave neither version installed.

## What Changes

- Explicitly schedule removal after Windows Installer transaction initialization.
- Keep allowed downgrades and the existing package identity, layout, payload and PATH authoring unchanged.
- Guard the authored change with a source-only XML check. Require independent disposable-guest evidence before claiming MSI rollback.

## Impact

- Affected spec: `distribution`.
- Affected source: `deploy/wang.msi.wxs`, `tests/msi-major-upgrade-schedule.ps1`, `docs/install.md`.
- This does not alter the separate PowerShell activation transaction, sign packages or authorize installation.
