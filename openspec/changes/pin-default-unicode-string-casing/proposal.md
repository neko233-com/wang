## Why

The VM currently uses Unicode string casing, but native casing only changes ASCII bytes. This changes display strings and even the number of scalars across execution paths.

## What Changes

- Pin both execution paths to Unicode 17.0 default, locale-independent full casing.
- Preserve multiscalar mappings and contextual Greek final sigma. No locale selection, normalization or case folding.
- Include one read-only table in generated native programs only when casing is reachable.

## Capabilities

### Modified Capabilities

- `language-core`: exact Unicode string casing in interpreted and native Wang.

## Impact

A deterministic offline table generator, one table, string-specific VM and native runtime changes, plus scoped Windows tests. No external dependencies at build/runtime, unrelated string methods, OS casing APIs, or public ABI changes.
