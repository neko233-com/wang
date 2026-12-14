## Context

Both graphs run 1 -> (2 or 3) -> 4 -> (5 or 6) -> 7. Only the owner graph continues from 7 to 8. The eighth site alone is not a discriminator: the older maximum chain also uses eight sites.

## Decisions

- Require the shared whole-plan proof, exact ordered true and false PCs and source ordinals, fresh per-site bindings, pure direct captures, scalar/owner types and initialized epochs. Preserve the private driver and reject callback aliases. The adjacency mask alone cannot encode truth order.
- Reuse the Unit bit and four-capture admission code. The owner graph uses 0x70924 with edges 0x0080404030080806. The four-Task graph uses 0xf3924 with edges 0x0000404030080806. Neither has an alternate schedule, scope marker, counted edge or Arc at capture two.
- Commit the new owner at PC4 only after the real predicate call and its failure check. Failure cleans the temporary clone immediately; the existing release thunk sees only old ownership bits. Never use an inferred Ready sign in place of either predicate.
- Check the incoming epoch before arming. Reuse the existing registration and worker logic; no eager waiter or helper thread for the inactive branch. A malformed tuple never takes ownership.

## Rollback and limits

Revert the compiler and embedded runtime together. Nested predicates and generalized CFG admission are outside this guarded change.
