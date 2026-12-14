## Design

Use the checked Integer::Signed(IntTy) in the existing same-width register descriptor and verifier. Signed narrow words in the i64 frame must already be the canonical sign extension of their exact width. The checked Compute.integer field selects the semantics of arithmetic; Store.ty selects those of a local compound operation. The existing Value::Int call/return tag, integer wrapping and trap paths stay authoritative. Signed order compares canonical words without unsigned casts. The source span in a binary instruction stays that of its checked expression or store.

The register path does not widen a slot to match a final contextual type, merge widths at calls or slots, or reinterpret signed bits. Do not add a cast, unary narrow operation, special negative-literal coercion, narrow range or new watch/task mode. Keep the previous signed64 and unsigned behavior. The archive holds source and metadata, not private instructions.
