## Design

- Resolve Less and Select through the existing SimdOp call path and operand list. Both VM and Cranelift preserve eager argument order. An ordered comparison uses the existing float relation and numeric error; Cranelift reduces the vector of unordered lanes only for the failure check, then emits a packed comparison.
- Selection normalizes each integer lane by comparing it with zero, then chooses complete binary32 lanes. Cranelift selects the bitcasts of the checked float operands using the normalized packed mask, with no scalar reconstruction or floating arithmetic.
- The new pair is not accepted into existing annotation or checked scoped-task proofs. No changes to ABI, vector storage, public layout, byte access, or native test failure handling.
