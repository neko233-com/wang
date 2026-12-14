## Why

A checked counted continuation could finish only by exhausting its range. It could not stop after a checked Task returned false or another condition indicated no more work, even with one direct and unambiguous lexical exit.

## What Changes

- Permit one direct loop-body statement of the form if condition { break; } after the leading checked await.
- Authenticate the checked break against the exact enclosing range. A true guard leaves through the existing convergence, cleaning iteration locals before retiring the induction slot.
- Keep the existing finite repeat, single frame, ticket and cancellation. Naked, nested or multiple breaks, else branches and continue remain unproven.

## Capabilities

### Modified Capabilities

- async-await: a bounded guarded exit from the checked resumable range.

## Impact

Checked planner, VM and PE lowering at the existing range exit. No native runtime or frame ABI change, or extra scheduler.
