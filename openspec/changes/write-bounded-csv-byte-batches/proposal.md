## Why

Wang can stream strict UTF-8 CSV into rows and encode text rows under a scalar budget. It cannot yet budget complete batches by exact wire bytes or write atomically into a caller-owned byte window.

## What Changes

Add a genuine Wang byte-oriented writer under the existing `csvbytes` package. Keep parser syntax, package imports and existing writer behavior unchanged.
