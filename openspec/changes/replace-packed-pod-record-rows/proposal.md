## Why

The checked packed POD local fits game data records without general array boxing, but it cannot yet replace even one complete row.

## What Changes

- Add direct same-nominal row replacement to an explicit outer-local `var [Record; N]`, preserving the existing fixed layout and read/copy rules.
- Build a checked index destination inside the existing Store plan. Evaluate RHS, evaluate index, check bounds, copy the complete row. Keep `let`, compound edits, fields, escapes and wider paths out.
- Verify ordinary source VM, checked archive and a fresh Win64 Cranelift PE.

## Impact

Packed places, checked stores, structured VM raw arena and native stack emission only. No parser, public storage ABI, ownership, scheduler or dynamic array changes.
