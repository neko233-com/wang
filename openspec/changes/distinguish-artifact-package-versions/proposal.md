## Why

A source package with version 7.2.3 was built successfully, but the artifact
only stored or displayed the Wang compiler's 1.0.0 version.

## What Changes

Preserve the source-declared release separately in archive and binary
manifest metadata without changing legacy producer or ABI semantics.
