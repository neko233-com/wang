## ADDED Requirements

### Requirement: Preserve the identity of compatible hot collection views

When a hot graph contains an array or mutable List, Map or Set and read-only views of that same collection, VM migration MUST retain a single detached backing store for matching source and destination storage kinds and type arguments. ReadOnlyList over an array MUST keep the array backing. The result MUST NOT depend on traversal order or merge distinct source objects. This does not grant mutation through a read-only contract.

#### Scenario: Mutable owner and multiple views survive a safe point
- **WHEN** a new generation mutates a retained collection through its mutable owner
- **THEN** all matching retained read-only views observe that mutation; a separate equal-valued collection and the original generation do not.

#### Scenario: A view occurs before its mutable owner
- **WHEN** a class field stores a read-only collection view before the corresponding mutable field in declaration order
- **THEN** migration preserves their shared storage just as with the reverse declaration order.

#### Scenario: A candidate cannot reuse an incompatible copy or publish a partial mutation
- **WHEN** a retained element fails conversion through the destination view or initialization fails after mutating a staged collection
- **THEN** the installed program, old object identities, contents and reload count remain unchanged; a compatible retry can still commit.
