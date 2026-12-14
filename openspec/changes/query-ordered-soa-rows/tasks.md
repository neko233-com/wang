## 1. Contract and implementation

- [x] 1.1 Define the immutable slot result, insertion points, strict stable order and caller precondition.
- [x] 1.2 Implement the four queries in Wang using the existing shape check and stable comparator.
- [x] 1.3 Cover ties, extreme keys, empty windows, aliases, invalid probes and storage, and keep the two particle output statements unchanged.
- [x] 1.4 Supply a [focused batch and independent host oracle](validation.md).

## 2. Windows evidence

- [x] 2.1 Verify only the soa Wang test file under VM and strict native using a CLI containing this package.
- [x] 2.2 Check the example and reference batch under source VM, isolated ABI 2 archive VM and Win64 self-linked PE; retain outputs, hashes and owned process receipts.
- [x] 2.3 Validate `query-ordered-soa-rows` and `soa` with OpenSpec strict and record exact tested scope.

[Windows results, hashes and limits](verification.md)
