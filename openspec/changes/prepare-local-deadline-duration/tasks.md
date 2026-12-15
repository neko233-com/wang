## Implementation
- [ ] Verify the immutable checked int32 prefix local and its only permitted read at the actual deadline call.
- [ ] Rebuild the checked prefix after opening an actual ABI 2 archive; preserve the original PC and zero spill layout.

## Verification
- [ ] Execute the scoped checker/archive and physical single-worker tests, including quiet close and unaffected unowned work.
- [ ] Run the finite portability fixture through source VM, isolated source-absent ABI 2 and a fresh self-linked Win64 PE.
- [ ] Validate this change and the exact canonical spec once integrated.
