## Context

The VM clears a Vec without relinquishing capacity. The Windows native integer path (ownership_runtime.inc, op 231) already detaches the slot array and zeroes its logical capacity. Native allocator reuse, committed pages, and process RSS are different measurements.

## Goals / Non-Goals

Release exactly the ended VM frame's references and storage before End returns. Preserve live handles into other frames, early slot indices through growth, and the existing rejection of invalid accesses. Do not change alias analysis, handle layouts, collector behavior, native allocation, or public observability.

## Decisions

Place the operation on ArenaBox. Set the dead bit before taking the vector, then release the outer frame borrow and the inner slot borrow before dropping the old vector. Repeated End detaches an empty vector. Capacity is asserted directly while a second owner still holds the descriptor. A live external owner distinguishes releasing the frame's share from destroying an unrelated resource.

## Risks / Trade-offs

Dropping stored values may cost time proportional to their destructors. No tracing collector was added. R7's separate no-extra-handle goal is **not met**: Alloc still constructs a VM Rc for the slot reference and native integer Alloc constructs an OwnRef. A native free event does not prove a page was returned or reused. The integer control covers observable End behavior, not hidden VM capacity on another backend.

## Migration Plan

No source or archive migration. Rebuild the VM host to pick up earlier release. Roll back the VM change and its capacity-specific assertions together; no COFF changes are needed.
