# Reopen an explicitly pinned resource selection

A caller that owns selection state may export a bounded snapshot of the selected installed partition index and its local generation. Reopen it in another process using an independently retained receipt digest and expected namespace. Do not introduce a store current pointer, file writer, recovery journal, or active release ledger.
