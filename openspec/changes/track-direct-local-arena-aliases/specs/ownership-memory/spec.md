## ADDED Requirements

### Requirement: Direct same-type local arena alias lifetime

Ordinary checking MUST preserve established local frame identity and possible End facts when binding another local directly from an Arena or ArenaRef identifier of the same checked type. It MUST report E_ARENA_ENDED on the Get or Alloc receiver when the tracked frame may have ended on a reaching path.

#### Scenario: A copied handle witnesses an ended frame
- **WHEN** a tracked frame ends through its original name or a local copy and a reaching path subsequently reads a copied slot or allocates via a copy
- **THEN** checking rejects the operation at the receiver, including chains of direct copies and a direct copy made after End.

#### Scenario: An unrelated or live frame is not poisoned
- **WHEN** another frame ends, a copied binding is reassigned to a live handle, or a path that ends the frame returns before the use
- **THEN** the checker does not transfer a stale End fact to the live use and previously created copies retain their own provenance.
