## Why

Wang's VM trims Unicode White_Space inside JSON array brackets. Native code trims only six ASCII characters. In a room checkpoint, a path such as `players[　+1 ].id` can silently lose its index on the native side: a read misses the player and a write can replace the array with an object. This is a mismatch within Wang's existing path syntax, not a new query language.

## What changes

- Use the existing Unicode trim helper for the bracket contents in the shared native path tokenizer.
- Cover lookups, updates, removals and write preflight using the same tokens. Keep literal keys, numeric parsing and the existing treatment of invalid fragments.
- Add focused Wang cases, a reproducible room-state fixture and fixed expected results. No API, archive, dependency or Json.Order change.

## Impact

Native callers previously relying on a Unicode-padded decimal index being skipped must use the intended path explicitly. Rebuild the matching Types object and CLI. This is one E03 / P0 strings case, not full JSON, Unicode or platform acceptance.
