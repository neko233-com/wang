## Why

Wang VM represents bytes and views as deterministic hexadecimal text. Native ToString could format a buffer handle as an integer; native interpolation and direct printing rejected those same types.

## What Changes

- Use one checked interpolation operand plan and one byte-text shape in both execution backends.
- Support deterministic bytes and view snapshots in native ToString, Print/Println and interpolation with the existing byte and hex primitives.
- Never stringify a buffer address, require UTF-8 input, or change buffer storage and alias semantics.
