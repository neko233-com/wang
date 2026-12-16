## Why

The single-buffer editor compares UTF-16 offsets against symbol extents. A position between the two code units of an astral identifier is numerically inside that range and could be mistaken for a valid query or rename request.

## What Changes

- Refuse positions that split one Unicode scalar before resolving a symbol or validating a rename.
- Preserve absolute stdin UTF-16 offsets and existing output at valid positions.

## Capabilities

### Modified Capabilities

- tooling-lsp: scalar bounds for single-buffer UTF-16 editor offsets.

## Impact

Only the existing editor query/rename boundary changes. No new CLI format, filesystem operation, editor plugin, parser or runtime behavior.
