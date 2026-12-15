## Why

A release consumer needs to see the checked typed interface and module graph of an already-built ordinary archive without accessing its loose project or running it. Byte verification and native retention do not provide that view.

## What Changes

- Add an explicit versioned check-only ordinary server ABI2 query.
- Report archive-local scalar signatures, matched graph, declared module list, referenced capabilities and baked policy separately.
- Keep normal archive load, ABI, byte verification and native retention unchanged.
