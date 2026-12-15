# Windows x64 verification

The focused checks and all five application stages passed on frozen W86. See [W86 Windows verification](../../../docs/windows-w86-validation.md).

- Core integration harness: `explicit_generic_class_constructors`, exactly `explicit_and_inferred_generic_constructors_share_nominal_instances` and `explicit_generic_constructor_types_are_assertions_not_context_or_escape`. These inspect the actual checked AST and constructor plans, exact shared keys and static refusals. Do not execute refused programs.
- One healthy three-file fixture under `tests/fixtures/explicit-generic-class-constructors`. Use the same pinned Wang CLI for source VM, build an ABI 2 archive, run it with no loose Wang source, build the default Win64 PE with no optional plugins, and execute that exact PE. Require exact raw three sources, no package links, and no extra wire capabilities.
- Independent output oracle: `22\n11\n-7\ntrue\nfalse\n-9\n42\ntrue\n`. The first two lines confirm declaration-order evaluation once. The remaining rows read the explicit replacement of an inferred local, a reversed tuple, and the separately qualified same-name module.
- The actual COFF from the same build should contain six private getter definitions: two for each of the three exact nominal instances. The inferred/explicit pair shares both definitions without coalescing either other tuple or the other module. This does not prove allocation-free construction, a stable public ABI, or other platforms.
