## Design

The existing graph verifier proves ordered argument registers and the exact semantic target signature. Before any CLIF is written, the native plan checks every call's exact module/key, declared native function ID and ABI signature against those registers. This does not need to inspect or recursively lower the target's body. A structured native target remains structured.

Use existing calls with exact register values, not a second evaluation of operands. In standalone mode the existing fatal error behavior is unchanged. For admitted synchronous helpers in native-test mode, a typed exit block uses the existing test status hook and old typed placeholder contract. The success successor alone can publish a result or move on to the next operand. Annotated case entries stay on their prior path and poll after invoking the helper.

Keep foreign/indirect/extern calls, take and mutable arguments, unproved modes, task frames, conversions and loop backedges out of this slice. No new ordering or failure guarantee is inferred for the target body, scheduler or FFI.
