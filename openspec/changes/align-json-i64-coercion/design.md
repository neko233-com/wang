## Decision

The VM is the reference: `wang-core/src/builtins.rs` handles the ordinary method through the free function, checks signed integers before floating values, then parses trimmed strings as int64. R5 and R9 constrain both the diagnostic and integer precision. The existing AOT `json_method` already evaluates the receiver once and unwraps the shared root. Keep that flow and change just the ordinary scalar import.

- Add one lazy integer-slot-to-integer-slot runtime import in `crates/wang-aot/src/lib.rs`. The separate `Json.Order` call and internal uses of the raw reader stay unchanged. No ownership transfer or mutable tree traversal.
- In `runtime_types.c`, switch on the existing kind of the unwrapped value. Only the integer kind uses the raw reader, preserving tagged and wide integers without converting through a double. Only the string kind calls `wang_str_to_i64`, which checks the entire length, sign, bounds and trim set and reports the untrimmed input on failure. This scan is linear in the string length; diagnostics may allocate. Do not derive length from a terminator.
- Do not send float boxes through the raw unchecked cast. Follow the existing VM conversion on an already materialized number: truncate finite in-range values; guard the exclusive +2^63 and inclusive −2^63 bounds before casting, using signed limits outside the range. A nonfinite box follows the ordinary nonnumber error: the VM's locked serde_json 1.0.154 converts a nonfinite input to null. This does not change the constructor, token parser or any other use of a float. The fixture covers ordinary +12.75 and −12.75 only, not general floating-point parity.
- Wrong kinds report the existing ordinary language error with `wang_fail`. No changes to checked task failure, test-mode return handling, shared root lifetimes, public layout, VM bytecode or archive format.

## Verification and rollback

Use the [focused validation plan](validation.md) with a regenerated Types object from the candidate, not a pre-change binary. No external service, order processing or mixed runtime. Revert the lowering and Types source together, then regenerate the matching object and CLI; don't stale-link either side.
