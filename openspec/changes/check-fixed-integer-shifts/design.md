## Checked call

Resolve the existing Math namespace and policy before specializing either name. A local or an imported module called Math still has its original binding and never gains intrinsic authority from spelling. The first argument is checked without the expected result type. It must already be an integer, so an otherwise untyped left literal needs an explicit cast or a typed local. The second argument is a direct integer literal with 0 ≤ n < W, where W is that first type's width; the checker never folds an arbitrary expression to grant a count.

The checked call descriptor binds the call, value, and literal expression identities. It stores the checked integer family and width, operation and count. The runtime operands expose only the first argument; it is evaluated once. Both backends require its checked type to agree with the descriptor. VM uses the same original width to sign- or zero-extend, shift, and reduce the result. Cranelift uses the corresponding integer instruction with a proven in-range count, truncates and extends using the existing per-width carrier rules. Wider context follows the shift. No dynamic failure, host integer semantics or target masking is used for admission.

## Scope

Do not add lexer/parser/formatter grammar; nested generic closers are unchanged. Keep Math policy on source and cold loads, and use the existing default AOT module-policy rule. Do not add a public FFI entry or change wire layout. A compiler predating this change cannot resolve the two new names, even when the existing ABI 2 container format is readable. Register-VM specialization and new annotation/task support are not part of this slice.
