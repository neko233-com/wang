## One shared bound, two distinct places

Use a shared checked layout constant for the maximum of two places. Keep each declaration's existing initializer ExprId, checked nominal layout, 1..8 rows and 4- or 8-byte alignment. A second initializer may read the already-declared first table; neither place is a language value.

The structured VM adds two fixed-size frame entries. An entry holds the declaration, exact layout and base offset in either the existing u32 slab or the existing 8-aligned pair slab. Before resizing, choose a free entry and checked end for the selected slab; only after successful reserve publish its entry. Do not retain a raw pointer across evaluation or another invocation. Keep both frame watermarks: a nested call appends after both lengths, then truncates both and restores the exact parent entries on exit. First cold growth of those existing slabs remains possible.

Win64 lowering allocates a separate sized slot per actual declaration. Its recorded identity and layout, not just the row type, select the slot. Keep the real existing 8-byte alignment check, signed bounds check before computing a row address, exact word copies, whole-RHS then one index evaluation for stores, and value-only reads. The maximum private payload per function is 256 bytes (two tables of eight 16-byte rows), not a total machine/VM frame measurement.
