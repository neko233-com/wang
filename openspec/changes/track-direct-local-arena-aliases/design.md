## Identity and flow

A checked identifier's type reflects the type at the destination after coercion, not necessarily the type of its source binding. Retain a witness expression ID for the known binding type as well as the Begin site. The binding of a slot has its own type witness and the owner's frame. Copy an origin only at an ordinary local Bind whose initializer is a local identifier of the identical checked Arena or ArenaRef type. No new type coercions or method-name matching.

End updates all in-scope origins of that frame. A join combines possible End facts and drops conflicting frame IDs; a surviving type witness identifies the declaration, never a dynamic owner. Reassignment clears the destination as before, not earlier copies. Locals in a loop body disappear on exit or backedge. No propagation through assignment RHSs, casts, parameters, fields, containers, returns or capture boundaries.

## Limits and validation

- Negative cases stop at build_sources diagnostics, including receiver spans. Do not generate images for those sources.
- Original validation used the source and fresh archive-only VM, an explicit Win64 rejection of alias copies, and the existing native direct-frame control. The separate `admit-win64-local-arena-copies` change only adds immutable direct strong-owner copies; the original fixture's weak copies and reassignments are not admitted by that change.
- Existing runtime guards remain necessary. This is a lexical check, not a general lifetime or escape proof. No editor changes: syntax, diagnostics transport and codes are unchanged.
