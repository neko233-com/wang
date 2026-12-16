## Decision

Mark ordinary ABI2 archive reopening as requiring entry presence, inside the existing linked-memory loader's initial normalized source map preflight. The restricted Embed and trusted snapshot paths retain their existing entry presence checks. Archive format, ABI, target, and link validation retain their existing precedence.

This is presence, not a change to source precedence when a separately supplied bare entry name collides with a standard package. Embedded import fallback, explicitly linked dependencies, and direct linked-memory callers retain their current behavior.

## Witness

The real checked C Embed cold and hot buffer routes refuse a complete archive whose normalized entry is the name of an embedded package but has no matching member. A wrong target continues to take precedence. The old result handle and function remain usable. Positive archives demonstrate normalized member matching and retain both embedded import fallback and an explicitly linked dependency.
