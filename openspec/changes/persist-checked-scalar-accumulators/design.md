## Writeback as a distinct checked mask

The existing frame assigns one scalar slot to an inferred outer var in the range's initializer stage. It uses the same physical carrier as immutable spills. In the iteration, the proof examines executable Statement::Assign and Store::destination. Only Place::Local for this active root slot is admitted, with the identical checked scalar type. Shadowing by the induction variable or any iteration binding is refused. No raw syntax or address is used in place of the Store plan.

A writeback mask is distinct from the initialized/new and outgoing masks. The generic VM and native Store engines still read the compound old value before the RHS and compute using the declared type. The resume edge saves the current local/SSA value along its actual taken path. On a guarded break, current pre-guard stores are saved and skipped suffix stores do not run. The induction slot is retired; the accumulator remains a rooted scalar. Failure or winning cancellation does not deliver another stage; existing Arc cleanup and one pending ticket remain authoritative.

Assignments in other resumable shapes, aliases, other mutable spills, aggregate or erased carriers, and nonlocal destinations are outside this proof.
