## Checked local storage

Only a private non-generic value declaration with fields (uint32, Arc<int64>) in that order qualifies. Natural size/alignment 16/8, offsets 0/8, padding [4,8) zero. The owner is neither a uint64 nor a POD field. ValueLayout::is_pod is computed from checked kinds, declared types and recursive child proof, not a name, field count, width or display text. Non-POD nesting and packed rows are invalid. Existing scalar/POD hashes stay unchanged. A separate A8 storage gate must show physical row alignment and clean reuse; eight-byte logical alignment proves neither.

## Authority and timing

- Identity is the nominal definition plus lexical bind initializer ExprId. Resolve every use to the live definition, not the nearest matching spelling in a global map. Include hidden branches and dead suffixes. Check constructor field operands against declaration order and checked types. Recompute on load; no serialized proof.
- A bind or plain local replacement consumes a fresh checked Arc.New(int64), borrows and retains an exact live Arc local, or copies a same-layout local and retains its member. Compute the uint32 field before acquiring the member, regardless of initializer spelling. No partially built owner may cross a failure edge.
- A replacement is keyed by target ExprId and RHS identity. Evaluate and acquire the new value first, then install it and release the outgoing member exactly once, even for self-copy. The existing lexical cleanup record stays in place. Copies are independent, not moved class bindings.
- A projection checks nominal slot and receiver binding. Numeric reads are values. The strong field is only the immediately borrowed receiver of checked Get() or Downgrade(); no transfer, boxing, dynamic placement or standalone alias. Weak results keep their existing lifetime rules.
- Reject unproved producers, unknown destination or member forms, nested records, arrays, argument/return passing of the record, globals, erased or generic uses, task/coroutine and external boundaries. Never recover by silently using ordinary word storage. Unproved forms must fail before execution and carry a source span.

## Execution and cleanup

VM stores a real strong Arc adjacent to the scalar in a dedicated value; cloning a record retains once, replacement drops the old value, and scope exit drops the then-current value. No pointer is serialized into a raw word array. Win64 may use a private scalar and handle carrier. Tag ordinary cleanup as fixed, but owner cleanup tracks a variable and a checked member slot, not the original SSA value. Read the current variable at each reverse lexical cleanup edge, including block fallthrough, early return, loop transfer and recoverable failure where supported. Mutually exclusive branches cannot rewrite a common cleanup entry at compile time. Use the existing ownership operations for new, retain, release and weak observation. No special casing of fixture names or outputs.

## Evidence boundary

The acceptance source covers reversed spelling, sole-owner self-copy, aliases, both branch outcomes, an early return while two copies exist, a current member changed on only one arm, a borrowed lexical owner, and final weak expiry. The focused diagnostics use separate, never-executed sources. Run one focused Rust group, a layout query, a strict Wang test and the same main as source VM, source-absent ABI2 and real self-linked Windows PE. Expected stdout: `owned record passed` and one LF. Require additional directed cleanup witnesses for any admitted early transfer or recoverable failure that the source does not exercise. This does not close general destructors, record ABI, arbitrary reference fields or aligned raw storage.
