## Context

Growing packed lists replace private backing storage while aliases continue to refer to the same owner. A range must never keep that old pointer or expose a byte view.

## Decisions

An explicitly typed immutable let in a checked nested block may create one `PackedRead<float32>`. The checker connects owner/alias, exact source/body, declaration and checked read sites. It disables both writes and growth of that owner until the block ends, including through any same-owner alias. The read window itself has no aliases or first-class value. Ordinary list, byte window and function signatures are unchanged.

Start then count are evaluated once before loan publication. Test signed dimensions by subtraction against current logical length. The runtime carries only owner/declaration with start/count; native carries scalar block values, not a retained data pointer. Get verifies relative extent before selecting a lane, reuses current binary32 conversion and yields a scalar copy. The VM unwinds block-local metadata on all exits; native can discard scope-local proof while retaining the owner's ordinary cleanup.

## Scope

No writable span, dynamic-generation checking of escaped views, raw byte access, async/scoped-failure transfer or borrowed parameters. Independently created nested call owners remain usable. The implementation does not change allocation contracts of unrelated code or promise general no-allocation annotations.

## Migration Plan

No existing caller changes. Remove the opt-in span or return to direct checked Get when a different lifetime is needed.
