## Why

A newly imported file need not have valid UTF-8 at its first save. The source watcher currently forgets the edge if decoding fails before the syntax cache sees the module. A developer can fix only that dependency and still see the old program indefinitely.

## What changes

Remember the exact bytes rejected when a local sibling source fails decoding. A later save retries the normal checked build without requiring another edit to the importer. This is not directory discovery, a new syntax-cache entry, a checker hit, or an archive behavior change.
