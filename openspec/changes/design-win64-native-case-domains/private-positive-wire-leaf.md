# W3b.4 · positive-only leaf model

Source draft only, separate from the [five earlier Rust tests](private-wire-plan-verification.md).
`crates/wang-aot/tests/fixtures/receipt_leaf.rs` is a test-only Rust source
with no target registration or module reference. It is not in a compiler,
entry point, runtime or transport. No producer is enabled.

The model separates one trusted issuer from the stateful encoder. Its
sole synthetic example supplies one exclusive sink and typed, single-use
values at these boundaries, not a constructor from names, bytes, status
codes or booleans:

1. Begin requires a verified owner, run, entry and exact two-root order.
   A real issuer would need [all build and launch evidence](private-build-obligations.md).
   The nonzero run/entry and digest are output fields, not evidence.
2. Open takes an actual admission for the next selected root. The model
   uses references to two distinct positions in one pairing, never a
   lookup by ordinal alone. The second epoch must exceed the first.
3. Quiet-pass requires that **same admission object**, retired with all
   required output completely written. A row or elapsed time does not
   give that proof. Repeat steps 2 and 3 once.
4. Done consumes an independent completion proof for the exact two
   retired admissions in order with all output complete. A successful
   callback must acknowledge the entire block. Any missing proof, failure,
   stop, integrity fault or uncertain write ends the attempt without
   successful finalization. There is no retry or drop-time output.
   Already written bytes cannot be recalled; an ambiguous final write
   must also fail the future launcher's independent result checks.

The pending witness `receipt_leaf_matches_the_healthy_wire_vector`
specifies six memory writes, 64 + 5 × 32 = 224 bytes, with an independent
literal hexadecimal expectation for the [v1 grammar](../own-win64-native-test-processes/private-case-wire.md).
Epochs 4 and 9 are example values only. Nothing here mints a real
admission, verifies a PE or validates writes, retirement or owner cleanup
against an OS. Bridging those effects is deferred. Neither earlier
`PendingImage` declarations nor the model output may authorize a launch
or settle results.
