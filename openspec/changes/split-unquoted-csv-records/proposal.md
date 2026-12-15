## Why

The bundled order report imports `orders.csv` through `csvstream.parse`. For its unquoted rows, the streaming parser currently materializes one string per input scalar and accumulates the same scalars before joining each field.

## What Changes

Use a one-shot string-only record and field path for inputs with no quotes, with the same Unicode, line endings, BOM, column, width, record limit and first-error semantics. Leave quoted parsing, public Reader state and methods, returned field ownership, capabilities, and report behavior unchanged.
