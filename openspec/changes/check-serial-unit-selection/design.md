## Context

The initial and later selections observe the same task, but do not share an expression ID, branch outcome, delivery ticket or committed spill epoch. The selected task in the second choice is the opposite one. Reusing the earlier projected result, eagerly testing both arms or treating a repeated slot as an already-consumed delivery is invalid.

## Decisions

1. Record a separate checked pair of root choices. In lexical PC order, 1 selects 2/3, both converge on 4, which selects 5/6. Both later arms reach 7. Only the retained graph continues from 7 to 8. Each nominal result is consumed immediately by a three-case match; only Ready maps to true. Validate the truth ordering and the second predicate's negation, including fresh source and cached body IDs. Reprove on archive load.
2. The retained worker has one immutable direct call in a private synchronous (bool, int) driver. Its three main invocations create independent jobs and owner baselines. Check each driver edge as a top-level main expression; never admit a callback, alias, loop or recursive entry. The four-task worker has one direct immutable binding in main. Neither route borrows a scoped handoff.
3. The first retained decision commits a flag, one clone and its value. The second prepares a new flag, another clone of the captured owner and a subtotal from the two saved owners. Its predicate prints the phase, then checks the phase and saved value in that short-circuit order. On a fault, release both the uncommitted locals and old frame owners exactly once; do not run a second arm or converge. Arm-local clones never enter the frame. The penultimate delivery commits one last bool. The final delivery checks the left-associated short circuit before checking and printing the subtotal.
4. The four-task proof stores only two booleans. The two predicate helpers must be distinct. A selected wait preserves the other target's independence until it is selected later. Never register an unselected waiter or reuse a previous wake at another PC.

## Limits and rollback

The nested graph has a second decision inside an arm and needs support for shadowed scalar values and lexical retirement. A slot mask or an eight-PC count grants no such permission. Keep the existing single diamond, scoped exchange and single-target sequence independent. Restore the previous matching isolated compiler/runtime pair to roll back. The checked IDs and proof are not serialized.
