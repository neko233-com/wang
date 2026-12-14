## Why

A normal typo in a transitive source import is surfaced as an unlocated project error even though the loader knows exactly which declaration selected the missing file.

## What Changes

- Report source-file open/read errors at the selecting import in filesystem source builds.
- Preserve the existing target-path message, diagnostic code, and JSON query shape.

## Capabilities

### Modified Capabilities

- `input-robustness`: correct the source location of selected import I/O errors.

## Impact

Filesystem module loader, scoped CLI regressions and documentation. No changes to name visibility, source I/O authorization, archive source resolution, runtime, or versioned query fields.
