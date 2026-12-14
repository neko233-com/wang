## Why

A regular Wang source from a Windows editor may include a UTF-8 BOM. Script parsing already handles it, but normal compilation rejected the encoding marker as syntax.

## What Changes

- Recognize one BOM at the start of ordinary source and script with shared offset rules.
- Preserve the encoding marker through formatting and retain byte-precise diagnostics.

## Capabilities

### Modified Capabilities

- `input-robustness`: UTF-8 input, formatter preservation and visible columns.

## Impact

Lexer, parser source handling, formatter, and CLI coverage. No change to bytes/string data or code generation.
