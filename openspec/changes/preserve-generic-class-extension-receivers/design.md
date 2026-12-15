## Decision

In `Checker::check_extension`, compare the already-checked receiver type with the selected function's first parameter before checking its explicit operands or recording `Res::Extension`. Use the existing recursive inferred-class carrier predicate on both sides. A mismatch is rejected; an exact match clears only this check and does not bypass other receiver restrictions. Do not recheck the receiver expression, admit a missing candidate, or change lookup, overload ranking, ambiguity, or real-method precedence.

IR prepends the receiver only after the checker records a successful extension resolution. Both backends consume that checked call; the ABI 2 archive carries source and is checked again when loaded. No new check belongs in VM dispatch, the Win64 calling convention, package serialization, or native cache keying.

## Evidence and limits

The proposed compile-time negative compares the ordinary direct call and the identical receiver passed implicitly: both must report `E_GENERIC_CLASS_TARGET`. It is not a runtime fixture.

The healthy three-file fixture defines `left.Cell` and `right.Cell` with different readonly fields and the same concrete `int32` argument. The checker test requires distinct nominal instance and getter origins and one ordinary extension on an extracted scalar. The backend oracle is three stdout lines, `7`, `9`, and `5`, for source VM, source-absent ABI 2, and the real Win64 no-plugins PE. This does not demonstrate extension calls directly on specialized class types, generic interface recovery, or new cross-module specialization forms.
