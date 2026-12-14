## Context

The checked integer handle route calls `wang_ownership` operations 228 through
234, not the old sequence helpers. OwnRef holds a frame plus an index, never
an address into the slot array. A frame is confined to its current owner thread.
This change neither relaxes that constraint nor permits additional aliases.

## Goals / Non-Goals

Return obsolete arrays to their actual allocator, including while outstanding
references retain the dead descriptor. Do not alter the Wang bump pool,
strings, pointer registry, weak/strong ownership, VM, hosted allocator, collector,
or task lifetime. Returning a block to the process heap does not promise RSS
will fall. General Wang heap counters are not process-heap evidence.

## Decisions

1. Use the existing Win64 kernel32 heap API signatures. Allocate and release
   **all** arrays for this configuration from the same default serialized
   process heap. Do not use a size cutoff, a prefix shared with another heap,
   a pointer-registry handle, or a caller-provided allocator. Keep OwnFrame and
   OwnRef under the prior general allocator.
2. Check the capacity before signed doubling or byte multiplication. Build the
   replacement off to the side. Keep existing order, index and bit patterns;
   on capacity or allocation rejection, retain the old length, slots and refs.
3. End clears the slot pointer and marks the frame dead independently of the
   reference count. A final owner drop without an explicit End does the same.
   Later descriptor cleanup must not release backing a second time.
4. Use a standalone x64 MSVC fixture with interceptors confined to that TU.
   It tracks successful allocations and actual HeapFree successes, disjoint
   live addresses, outstanding bytes and peak, not working set or free_n.
   Retain the older array during copying; peak includes that overlap.

## Risks / Trade-offs

Even small arrays now incur process-heap calls on this backend. Existing
Win64 pointer code already imports these kernel32 names. A fresh, matched
runtime-types object and real in-tree PE remain required to verify linkage.
An OS allocator error must not be counted as a successful return.

## Migration Plan

No user migration. Integrate the bounded fixture, targeted Wang and real PE
receipts together. Roll back the source and its matching object together.
