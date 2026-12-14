## Why

A checked consumer may need the result of its first child to decide **which
value** to pass to the next child. Computing both values eagerly can trap
before the decision. The existing two-child proof accepts only one int32
local or literal as its next argument.

## What Changes

- Admit a pure two-arm boolean match at precisely the second argument.
- Keep both arms in the lexical and failure proofs, but evaluate one at run time.
- Preserve one common producer, one direct await, and one owner transfer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: conditional scalar values on the private serial delivery edge.

## Impact

This is a private checker change against `dad5959`, with focused source,
archive and worker tests. No default compiler switch, new syntax, public
launch route, persisted plan, runtime binary or ABI change.
