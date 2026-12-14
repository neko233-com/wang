## Decision

Recognize take contextually before a parameter identifier, never as a globally
reserved word. Keep consumed positions in checked function and call metadata.
The proof uses executable statement/control/store/constructor and call plans.
Its owner fact survives only when every incoming edge proves a fresh handle.
An ordinary exposure loses that fact; a direct field read need not expose a
shallow owner. Reassigning a moved local from a fresh constructor restores it.

Only direct named, unannotated, nongeneric, synchronous module functions can
declare take. Restrict initial class shapes to scalar, enum and string fields.
Take an untouched local or formal, or a fresh constructor. Do not infer owner
identity through constructors with reference fields, opaque returns, any
casts, global storage, aggregate projections or frame/FFI/async boundaries.

VM extracts the slot value at the taken operand's evaluation turn; native
captures and clears its local slot. There is no extra target allocation or
new destructor rule. Dynamic invocation, spawn and host function lookup do
not establish these proofs and must fail closed. Archive source is checked
again on consumption, applying the same syntax and proof.
