# Verification

Windows x64 detached ff1e5d4 before integration.

- Baseline with regenerated COFF runtime: an erased identity with explicitly
  typed locals worked on both backends. Without contextual result types,
  `Io.Println(pass(1.25)); Io.Println(pass(true));` printed on the VM but strict
  native rejected the `<generic>` print operand. A missing adapter symbol from
  an older embedded object disappeared with regeneration, and is not the
  reported baseline defect.
- Offline workspace check; 17 core tests (4 new, plus 13 take/var), 10 CLI
  foundation tests and 6 stable-identity tests passed. Object-level AOT test
  proved private F64 and I8 parameter and result signatures, two real
  relocatable code definitions, and absence of the erased float adapter.
- Strict VM and default Cranelift PE passed both checked Wang tests, zero
  unsupported cases. Standalone three-module PE and VM output were identical
  bytes: 1.25, 2.5, true. The two template definitions have the same short
  name but separate checked identities. Formatting and OpenSpec strict
  validation passed (196 items).
