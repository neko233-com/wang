## Design

- Classify explicit case signatures in one checker helper and carry the resulting closed lane on the checked nominal case. Reuse the existing scalar type and mask metadata; do not reuse the Option/Result carrier or family.
- Check arity and exact source operand type; only an in-range contextual integer literal may pick a numeric lane. VM checks the ordinary value tag, and Cranelift packs the actual Boolean I8 or integer I64. A lane-specific tag comparison precedes binding and sees zero padding; binding yields I8 Boolean, sign-extended int32, or zero-extended uint32.
- Keep the existing owner, ordinal and width, source-public caller and module proof, host rejection, native pruning, and wire format. A unit-and-bool enum needs no dummy int32 case.
