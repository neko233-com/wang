## Why

Ordinary source loading accepted 65 active imports, and the packager could
produce an archive the same toolchain would not open.

## What Changes

Use the same active-depth budget for filesystem and archive source loading
and reject an overlong chain before producing new build artifacts.
