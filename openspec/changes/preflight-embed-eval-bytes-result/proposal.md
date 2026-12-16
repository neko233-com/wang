## Why

A source eval requesting the result of a checked byte-buffer main can never represent that value in the v1 C slot. The existing rejection happens after cold publication and user effects.

## What Changes

Reject that statically known result shape before installing or evaluating the source. A null output retains its existing discard semantics.

## Capabilities

### Modified Capabilities

- `embed-value-handles`: reject a requested direct byte-buffer eval result before any state or output publication.

## Impact

The existing unsupported-value status remains the same. Dynamic results, named calls, load/archive behavior, and C layout are unchanged.
