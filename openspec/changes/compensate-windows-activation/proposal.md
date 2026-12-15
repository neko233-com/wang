## Why

The installer used to delete the old junction before creating its replacement and wrote the user PATH separately. A later error could leave the user's last working selection lost.

## What Changes

- Stage and verify a managed junction replacement before moving the existing known link to a backup.
- Use a shared activation path and compensate synchronous link/PATH failures without deleting installed versions.
- Keep a fixed-order cooperating lock, preserve the exact raw PATH state, and fail closed on an unknown current link.

## Impact

Windows PowerShell install activation only, including explicit installed-version selection and activation after an offline extraction. Online download and extraction paths, MSI layout and publication remain separate.
