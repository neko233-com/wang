## Context

The root selects PC2 or PC6. PC2 alone can select PC3 or PC4. Those two arms converge at PC5, then PC5 and PC6 at PC7. Only the Arc form continues to PC8. Identical site counts do not imply the same graph.

## Decisions

- Revalidate the full Unit proof and exact depth, orientation, identity and mask of each site. Tie inner scalar spills to the same lexical region at PC2 and PC5, not to a matching name or depth alone.
- The owner form authenticates 0x70a24 and edges 0x0080404010100c22. Incoming masks are 0,7,63,63,63,7,7,71. The only retained spill is bit 1. PC5 narrows to 7 without initializing anything; PC7 adds bit 6, never a compacted slot.
- Four Task captures require 0xf0b24 and 0x0000404010100c22 with masks 0,1,7,7,7,1,1. Only the true outer arm sees the integer local.
- Reuse the depth-aware binding and lexical cleanup of the existing backend. The predicate call and its real failure check precede publication. A lexical clone is cleaned when its helper fails or the arm exits. The generated release-only callback drops committed owners exactly once.
- Scope and loop markers remain illegal. The runtime validates the complete selector, edge and width tuple before admission and the incoming epoch before any later park. No dormant worker or unselected wait is created.

## Limits and rollback

No general graph interpreter or additional nesting. Revert lowering and generated runtime object together if necessary.
