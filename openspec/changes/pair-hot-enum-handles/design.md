## Context

An ordinary enum is an integer at runtime, not an object with a stored
module key. An Rc, Arc or Weak keeps its allocation. It cannot be converted
by rewriting the selected member, and a weak observer may already be dead.

## Decisions

1. Change only the existing type predicate in the retained-handle branch.
   Keep the tag check, diagnostic, preflight order, publication and cloning.
   Require the same outer handle kind. For any payload other than a direct
   ordinary enum pair, keep the previous checked-type equality.
2. Resolve each declaration in its own checked project and require its
   ordinary declared type. Use the existing module pairing and the enum
   name even when the two local keys are identical. Neither import order
   nor a textual source alias provides the pairing.
3. Require the entire member-to-code mapping, not a matching live integer.
   The checker guarantees unique names and codes. Compare ordered pairs
   first, then index names for a declaration reorder. No payload inspection,
   borrow, mutex acquisition or weak upgrade is required.

## Limits and alternatives

Remapping a class this way would leave an object with an old runtime key.
Class layout, nested nominal arguments, dynamic erasure and shared mutable
state isolation need independent proofs. This change neither grants those
proofs nor turns local type keys into a persistent format. To deliberately
change an enum domain, initialize a new slot or reload cold.
