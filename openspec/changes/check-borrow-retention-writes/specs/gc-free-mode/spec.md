## ADDED Requirements

### Requirement: Tracked input borrow at explicit retention writes
With `--ownership`, a write of a tracked input borrow to a global, field, index or a designated retaining argument of a resolved built-in container mutator MUST report `E_BORROW_ESCAPE` on the stored value. Local flow and ordinary calls do not themselves constitute retention.

#### Scenario: Explicit persistent destinations
- **WHEN** a direct assignment stores a tracked input borrow in a global, object field or indexed slot
- **THEN** the stored expression is rejected, but copying scalar data or storing an independently owned object is allowed.

#### Scenario: Resolved intrinsic and unrelated user method
- **WHEN** an intrinsic Insert or Enqueue retains a tracked borrowed argument
- **THEN** the argument is rejected; a user method with the same name is not treated as that intrinsic.
