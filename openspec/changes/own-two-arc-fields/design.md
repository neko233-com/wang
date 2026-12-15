## Checked layout and placement

Use the existing private four-word carrier. The last pair (words 2..4) always owns one Arc<int64>. The first pair is either a uint32 tag and zero padding or another Arc<int64>. The checked layout derives this distinction from both declared types, positions and intervals. Both forms are non-POD. A shape fingerprint is not an authorization.

Keep the existing whole-source proof, including dead statements, lexical shadowing, writes and callback reachability. Use the declaration-ordered constructor plan; each strong field must consume a direct fresh Arc.New(int64) or retain a stable local Arc initialized that way. Recheck site, slot, input and destination identity on use. Allow only direct Get and local Downgrade on a borrowed field. Disallow aliases, mutable fields, generics, globals, callbacks, suspension, crossing a function boundary, embedding or packing the record.

## Acquisition and retirement

- Evaluate each initializer exactly once in declaration order. The first acquisition stays live during the second. A successful local copy retains each strong field separately, including two references to one cell.
- The VM holds real strong values, not raw words. A failure unwinds the unfinished local; field order in the carrier gives reverse declaration-order destruction of a completed record.
- Win64 uses the existing cleanup stack. Push the first owner as a temporary before lowering the second expression, including its calls. Failure edges see that prefix and the old destination. On success the temporary transfers into the full value without a release. Install the new value, then release the outgoing fields in reverse order. The lexical cleanup reads current SSA on the selected path and releases the last field first.
- No new retained layout crosses archive, reload, embedding or external ABI boundaries. A source archive must recheck. No public identity is derived from a layout hash.

## Limits and rollback

Only member order within a record is specified, not the order between unrelated VM locals. Recoverable VM failures and native test-mode exits are distinct from fatal process termination. No guarantee for fatal traps, user destructors, general references, owner transfer in tasks or memory-pressure recovery. Revert both consumers and the admission/proof change together: an older checker must reject the two-owner declaration before execution.
