# Verification

Windows x64 detached baseline 20d7bce. Rebuilt baseline CLI rejected
the marked pair declaration with E_GENERIC_DECL before lowering.

Eleven focused core tests passed, including one-type callable templates,
methods, acyclic forwarding and budgets. New checks verify reversed input
and declaration order, output from either slot, matching and reused keys,
wrong/missing input, conflicting widths and forbidden composition.

The native test found three private code definitions and concrete
F64/I8 or I16-in-I64 parameter and result carriers; the erased float
adapter is absent. The single tracked Wang fixture passed both strict
VM and Windows PE, no unsupported. Checked capability scope matches the
foundation table, still partial. Scoped OpenSpec valid. No full or
cross-platform gate was run in this lane.
