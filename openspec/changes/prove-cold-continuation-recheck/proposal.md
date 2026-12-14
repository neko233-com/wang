## Why

A source archive must reconstruct the checked continuation from the source it
actually contains. Checking only the output of a deadline sample does not prove
the target order, join projection or ownership carried between two waits.

## What Changes

- Exercise cold archive checking with a two-site continuation, including a
  changed source under the same metadata and a non-Task boolean at either site.
- Check the executable bindings, task operands, edges and live spill types.
  No language switch, runtime change, public ABI or new launch API.

## Capabilities

### Modified Capabilities

- `async-await`: verify that an explicit resumable launch is re-proved at load.

## Impact

One in-process integration test target in `wang-core`. The fixture is embedded
in the test; it does not add a public API or a Wang test identity.
