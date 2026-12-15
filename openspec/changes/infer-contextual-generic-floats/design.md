## Decisions

Collect one concrete numeric anchor per existing type-parameter ordinal. Resolve only the matching literal family, then use the ordinary checked coercion and exact-type comparison. Do not re-evaluate arguments or consult another slot. The VM and Cranelift already consume the checked float width. Integer-only arithmetic bodies stay integer-only.

## Risks

Rounding at the call site must not accidentally use float64 or narrow a typed float64. The positive tests distinguish both widths at the float32 precision boundary. Mixed-family rejection is tested in both orders.
