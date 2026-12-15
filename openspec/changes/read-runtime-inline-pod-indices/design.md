## Admission

Check the receiver as a record field and check the index independently of any type hint. A runtime operand must already have type int32; literals keep the existing compile-time bound and diagnostic. The checked site records owner declaration key, receiver and field IDs, field slot and index ID. Lowering rechecks them against the same declared and laid-out field. Like literal projection, scalar use can widen in context but a same-width record is not proof of nominal identity.

## Execution

Project from at most four existing legal ValueSlot intervals. Both backends evaluate the receiver, then the index, once; the receiver is an already copied record. The VM validates the relative integer and unpacks the selected slot. The native guard rejects negative and too-large values before switching between prechecked constant slot projections. The merge value is the existing scalar or POD record carrier. Both invalid branches reuse the checked packed-record array index message, including existing captured task failure plumbing when applicable. No dynamic pointer calculation or new managed storage is used.

## Boundaries

This does not lift the current POD layout, container visibility or effect-proof limits. It does not introduce a first-class fixed array, support writable projections, change dynamic Array/List, or close either general contiguous containers or general views.
