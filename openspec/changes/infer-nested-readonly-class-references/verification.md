# Verification: one-level inferred readonly generic references

The selected checks and all five application stages passed on the frozen W85 Windows x64 candidate. See [W85 verification](../../../docs/windows-w85-validation.md).

- Compile the scoped Core integration harness `nested_generic_reference_products`. Select `nested_reference_products_keep_qualified_ordered_slots` and `nested_reference_products_stay_closed` exactly. Check static identities, declared field order, field operand ExprIds and types, concrete getter bodies, visibility, lack of inline layout, and expected ordinary checking refusals. Do not execute refused Wang programs.
- Use the three exact files under `tests/fixtures/nested-generic-reference-products`. Run source VM, build an ABI 2 archive, run it with no loose Wang source, build the default Win64 console executable with no optional plugins, and run that PE. The expected archive is the three-module source graph with no external links or additional capability.
- Independent stdout oracle, one LF per line: `22\n11\n-12\n34\ntrue\nfalse\n66\n-55\n-55\n66\n`. The first two lines come from inputs to the reference constructors, despite the opposite spelling at the enclosing site. The rest come from both exact module types, the reversed tuple and same-tuple field reads.
- Inspect the actual AMD64 COFF from the same build. Decode private `wang_specialized_` getter names to check distinct qualified owner keys and ordered argument entries. No particular instruction encoding, no-allocation or public ABI claim follows.
