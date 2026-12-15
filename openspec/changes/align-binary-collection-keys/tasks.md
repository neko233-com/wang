## 1. Contract and implementation

- [x] 1.1 Trace the VM and native comparison path and document content equality, ordering and shallow snapshots in language-core R19.
- [x] 1.2 Select the existing byte-range comparison for concrete buffer and view keys or elements only.
- [x] 1.3 Add one positive in-memory consumer with distinct backing storage, unequal lengths, empty windows, duplicate updates, removal and reinsertion.

## 2. Focused Windows validation

- [x] 2.1 Verify the assembled source and default CLI. Compare source VM, isolated source-free ABI 2 archive and direct Win64 PE against the fixed oracle.
- [x] 2.2 Check the fixture's format and strictly validate this change and language-core. Record the bounded process and artifact receipts described in [validation.md](validation.md).

[Measured results and limits](verification.md).
