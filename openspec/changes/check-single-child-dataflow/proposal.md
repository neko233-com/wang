## Why

The opt-in int32 continuation still depended on a four-statement consumer
and a particular observation call. That conflated what a task computes with
where the scheduler can suspend it, and did not prove that arbitrary locals
die before transferring to the child.

## What Changes

- In the private typed compiler only, derive PC0 and PC1 from one fresh
  int32 start followed by one immediate await and nominal projection.
- Check each phase's lexical inputs separately and retain an ordered
  identity proof against both fresh and cached statement lowering.
- Apply the existing failure-closure policy to the synchronous portions
  including all terminal expressions and both sides of a branch. Do not
  require any output statement or select a proof by product code or values.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: prove one local int32 child without a fixed consumer template.

## Impact

Checker, checked statement/continuation projection and scoped failure
analysis in wang-core. Source and archive consumers must both recheck.
No archive revision, new launcher, default switch, slot/capture layout
change or authorization for other async profiles. The private VM and Win64
lowerings must consume the same proof before integration.
