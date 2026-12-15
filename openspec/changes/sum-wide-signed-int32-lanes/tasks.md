## 1. Source

- [x] Add the checked concrete unary signed reduction and the VM widening implementation.
- [x] Lower the native operation to packed widening, pair sums and a single final scalar extraction.
- [x] Add a healthy signed-tile witness and checker/native structural proof source.

## 2. Evidence

- [x] Run only the new three named checker tests and one Win64 AOT structural test.
- [x] Verify the same healthy fixture in source VM, a no-source ABI 2 archive and a real default no-plugins Win64 PE.
- [x] Validate the dedicated change and record actual passing scopes.

See the [W77 local evidence](../../../docs/windows-w77-validation.md) for actual scope and receipts.
