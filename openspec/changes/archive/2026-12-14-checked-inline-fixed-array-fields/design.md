## Design

A distinct fixed-field type contains one int32/float32 element description and a checked length of 1 through 4. Only an immutable field of a value struct may declare it. Initialize it from an exact-length bracket literal, evaluating record fields in declaration order and its elements from left to right. The constructor plan expands the child into existing packed scalar intervals, not a VM collection. Its bytes contribute to the enclosing 16-byte maximum. Reading a constant index projects one checked scalar lane after evaluating the record receiver exactly once. No complete fixed field is materialized as a first-class expression.

The existing logical layout and structural fingerprint include the field's fixed shape, size and offset. Private record carriers and existing flat/nested identities are preserved. Existing [T] dynamic arrays keep their source and runtime rules. Index and count failures occur before execution.
