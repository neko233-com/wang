## Why

An agent can inspect byte edits with the existing rename preview, but cannot
hand an operator a conventional text patch without reimplementing byte edits.

## What Changes

Add a read-only patch handoff for a single file. Require a prior preview's
snapshot digest and rebuild the matching checked semantic rename from the
current admitted source graph before rendering bounded unified diff bytes.

## Non-goals

No apply, multi-file patches, Git invocation, new symbol scope, overrides for
stale inputs, external writer synchronization or alternate compiler semantics.
