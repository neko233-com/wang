## Why

Outside a workspace, `--all` can check or package the manifest's default entry instead of an explicitly selected file. It can also reject a valid test directory because it is not a package. The existing R7 contract requires ordinary command behavior when no workspace is found.

## What Changes

Use one optional workspace lookup for check, build and test. Only a discovered workspace can replace the requested target with member roots. The ordinary path retains the caller's arguments and error behavior.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `task-runner`: pin R7 fallback selection for single files and test directories.

## Impact

CLI dispatch, isolated Rust CLI tests, workspace documentation and R7 only. No changes to manifest discovery, package policy, member ordering, artifact layout or test execution.
