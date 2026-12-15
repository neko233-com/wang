## 1. Prepare independent inputs

- [x] 1.1 Compare the package, old test file, inventory example and byte-window contract; retain the existing entry points.
- [x] 1.2 Add the independent literals, guarded windows and nonfatal failure assertions in one consumer. Record exact data, wire derivation and expected hashes in [the scoped plan](validation.md).

## 2. Windows verification ([results](verification.md))

- [x] 2.1 Pin the default candidate CLI to the package source. Check formatting on the new input and run the original five cases once per VM and strict native mode.
- [x] 2.2 Match the corpus and inventory example separately against the reference bytes in the source VM, an isolated ABI 2 archive and the actual self-linked x64 PE. Capture artifacts, exits and owned Job cleanup.
- [x] 2.3 Strictly validate this change and `stdlib-baseenc`; record the precise tested boundary, not the broad platform, policy or release status.
