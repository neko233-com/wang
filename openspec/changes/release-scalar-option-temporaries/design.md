## Decision

Extend only the ordinary direct-call proof. Require a resolved non-extern free function, matching declaration and arity, immutable non-transferring parameters, and an exact call result of `InlineSum::Option(payload)`. The payload is the checked bool or fixed integer lane, independent of whether the existing carrier is packed or split. `RcOptionI64` is never admitted, including for None.

Use the existing executable body walk for scopes, branches, scalar bindings and reads. Every executable return must resolve to the same layout: None with no arguments or Some with exactly one checked scalar of the payload type accepted by the observer walk. An Option-valued helper call, bare reference, alias, write or unproved companion cannot justify releasing an argument. This is an ownership certificate, not a reason to reject a legal source call.

## Lifetime

The proof records only fresh integer Rc/Arc constructors and clones of checked locals in argument order. A named owner stays borrowed. Existing native direct-call lowering records each fresh value after evaluating it, before subsequent operands. On return it captures the result before dropping the suffix in reverse. No earlier operand is shortened and no result is reinterpreted. The VM needs no change.

This does not change extension eligibility, Result.Try, non-returning traps, unwind policy or an owning Option's niche. Weak observations establish logical lifetimes, not allocator reclamation or a process memory bound.
