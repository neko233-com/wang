## Why

Walking the parents of a relative path can stop at an empty path. A nested bare file could miss the enclosing package, losing local dependencies, policy or lock validation. Even a relative path from the package root could leave the loader with an empty root.

## What Changes

- Anchor direct-file discovery before walking ancestors, independent of the caller's spelling.
- Keep the requested file as entry, preserve relative diagnostic labels and leave directory lookup unchanged.
- Test actual local manifests, checked native inputs, denied modules and malformed inputs without invoking Git or running a CLI process.

## Capabilities

### Modified Capabilities
- `language-core`: distinguish independent source files from files attached to a package.
- `module-gating`: consistent nearest-package discovery for direct file inputs.

## Impact

Only the core manifest discovery path, its focused integration target and user documentation. No changes to source archives, native cache identity policy, compiler backends or package resolution.
