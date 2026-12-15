## Context

The checked call contains ordered argument IDs. A helper's signature supplies
the parameter index and interface key; the existing initialization table
can prove the class of an immutable global independently of coercion.

## Decisions

1. Keep operand evaluation first. Only ordinary synchronous direct Wang
   calls with matching arity and no generic, take or mutable parameters can
   bind a receiver. Require a resolved global in the existing immutable
   table, the checked interface type and explicit implementation.
2. Key both the per-root visited set and shared facts by the qualified
   function and its ordered proven slots (index, local name, interface and
   class keys). Equivalent contexts may share facts but not the initiating
   diagnostic span. An empty context retains ordinary function analysis.
3. Require a checked local identifier of the exact interface at the selected
   call. A new binding hides a parameter only after its initializer; scope
   exit restores it, including early transfers. Use the original class
   implementation lookup and never enumerate same-named methods.
4. Proofs originate only at syntactic calls with global arguments. There is
   no argument forwarding or combination of caller facts. Recursion can
   revisit only these static contexts or the empty one. Local values,
   factory results, mutable and hot globals and reflection are not new
   sources of receiver identity.

## Delivery

The change owns only the initialization scan in production. The focused
checker suite and language-core specification document the new rejection.
Reverting the scanner changes together removes both the binding and its
context-sensitive cache keys.
