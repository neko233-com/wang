## Design

A direct write window can be the origin of a child but a child cannot be the origin of a further reborrow. Same-block rebinding and a read parent are rejected, not dynamically cast. The checker records the exact canonical place, constructor and parent token. At shared IR admission the child's initializer pointer must be in its cached checked lexical body, with the parent bound earlier on a strict ancestor path. Verify that ancestor with the existing direct-span proof; an expression ID alone is not authority.

The VM and Win64 lowering evaluate operands in ordinary source order while the parent token is active. Only after checking against the parent count may they add the parent's already bounded absolute start and install the child token in the existing owner slot. Offsets are element offsets, not retained pointers. The existing per-block snapshots keep outer loans and restore them on lexical exit. Bounds failure never installs the child. No more owner capacity, backing allocation, cleanup entry or hidden argument is added.

Deliberately not implemented: async or formal transfers, generic MemView changes, a read-mode upgrade, multiple active loans of the same owner, arbitrary nesting or shared packed storage.
