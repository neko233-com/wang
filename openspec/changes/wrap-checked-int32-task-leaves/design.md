## Decisions

Retain the existing exact checked leaf and immutable parameter proof. Admit only signed Int32 unary negation, addition, subtraction and multiplication over that parameter or numeric atoms. Restrict recursion to eight AST levels and 31 nodes, including the synthetic magnitude of the minimum signed literal. Reject calls, casts, division and other shapes even if a result might be folded.

If an operation has already been folded, independently derive its signed wrapped result from the certified AST and compare exact checked bits. Sealed Win64 codegen truncates to 32 bits and sign-extends within the exact worker expression path. The existing source VM already uses typed integer semantics. No native width policy is installed for main, capture expressions or ordinary worker functions.

## Validation Boundary

Signed-edge, negative and composed expressions can establish final result parity when run; the per-operation lowering is separately verified by inspection because these operators also form a modulo ring. The final oracle alone cannot distinguish a backend wrapping only at return. No runtime result or archive behavior is asserted by this proposal.
