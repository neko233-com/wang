## Context

A continuation can hold four captures and twelve spills. Borrowing the last spill for a Unit control is incompatible with a full live mask. The private callback already accepts a 64-bit argument separate from its returned action.

## Goals / Non-Goals

Support one or two linear checked Unit waits. Do not permit arbitrary selectors, alternate PCs, local child production, loops, synchronous fallback or nominal outcome spills in this route.

## Decisions

- The common PC1 identity proof covers the entire checked worker. Validate the packed graph, capture kinds, cross-PC spill boundary and site binding before capture evaluation. Rebind the exact await and operand at each generated PC, including a second observation of an identical handle.
- Single wait: existing mask `0x10000`, no edges. Pair: `0x30004`, edges `2` (PC 1 slot 0 → PC 2 slot 1 → stop). Both handles must pass the original registry check. Pair captures are Task/Task/Channel, Task/Task/Channel/Arc, or Task/Task/Arc/scalar. A zero scalar is valid.
- Preserve bit 40 and the ordinary selector word in the frame, stripping only admission bits 41–43. Neither edge nor target is rebuilt from runtime values. The same ticket rearms via the existing dispatcher.
- Unit callback control 3 means Ready, 4 Cancelled, 5 Failed. Reject an invalid route, PC, cycle, Start or duplicate before invoking the body. Check the full callback word before narrowing and the byte before nominal projection. Control 2 only releases; it is not the returned action 2 which parks on PC 2. Legacy Join remains 0/1 and the signed-child payload path retains control 0.
- Unit delivery no longer uses either private signed-child lane. All twelve ordinary spills remain available. Existing raw-word and initialized-owner cleanup applies on every exit.

## Risks / Trade-offs

Rebuild the embedded object and compiler together. Do not mix private versions: an old Unit thunk expects control 0 whereas this one accepts 3–5 only. Roll back the combined compiler and object as a pair.

## Ownership

Native lane: `crates/wang-aot/src/{lib.rs,typed_unit.rs,runtime.c}`, the corresponding `windows_{unit_pair,unit_captures,resume_outcome}.c` fixtures and this change. The checker owns the shared source fixtures and PC proof. Integration owns COFF regeneration, coordinated Cargo and actual PE checks.
