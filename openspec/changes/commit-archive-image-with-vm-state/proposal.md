## Why

A preserving archive replacement already installs code, globals, and capability policy before releasing buffered console output. Its byte-exact identity is assigned later by the caller, so the code and archive identity can disagree if a post-commit host callback unwinds.

## What Changes

Publish the observed archive digest at the same VM commit as its code, globals, policy, and reload count. A rejected candidate leaves the old digest in place, and a non-observed successful load clears it. Reoffering the installed image does not repeat initialization.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: commit the checked VM's exact archive identity before post-commit callbacks.

## Impact

Checked VM archive paths only; no archive encoding, ABI, consumer admission, native backend, shutdown, or guarantee of recovery after arbitrary host code unwinds through a running Wang frame.
