# Verification plan

Source-only until the grouped Windows gate is approved.

- Run exactly `readonly_generic_local_annotations_preserve_existing_checked_identity` and `readonly_generic_local_annotations_do_not_infer_types_or_enable_escape` in Core integration target `annotated_readonly_generic_locals`. These check the same nominal instance and ordinary checked binding/getter plan, no extra registered class, and static refusals. Do not execute refused programs.
- Use the three exact files under `tests/fixtures/annotated-readonly-generic-locals` with the same frozen CLI. Compare source VM, source-absent ABI 2, and an actual default Windows AMD64 PE after its no-plugin build. Check three original raw sources, no package links and no wire capabilities.
- Independent stdout, LF after each line: `-18\n42\ntrue\nfalse\n-18\n77\n-33\n`. The annotated aliases read their exact children in an inner block; the original remains readable afterward. The single 77 is the ordinary initializer observation, not a new conversion or extra evaluation. The last sample is the matching independently typed constructor.
- If checking the native object's symbols, use the same COFF produced by the build. Expect two separately qualified leaf getter pairs and the two outer getters; do not count separate generation for annotations or assert anything about dynamic ABI or allocation.
