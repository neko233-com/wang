## MODIFIED Requirements

### Requirement: Checked synchronous cold-prefix facts

Cold initialization analysis MAY add evidence from a bounded checked prefix that keeps the actual nominal receiver and proved Boolean together. It MUST respect the loaded declaration order and normal operand, assignment and return edges. An unproved continuation MUST NOT publish state or authorize another call edge. This proof does not replace existing diagnostics or impose a general policy on opaque calls.

#### Scenario: A certified receiver reads through an applicable guard
- **WHEN** a normal checked store selects an interface implementation and a proved Boolean in that same cold state determines the edge
- **THEN** the checker follows that implementation and branch, reporting `E_GLOBAL_INIT_ORDER` at the initiating call if the taken edge reads an unready required global

#### Scenario: Unknown inputs, aliases and effects
- **WHEN** a continuation cannot be proved, an earlier effect may change state, or a source belongs to a different qualified slot
- **THEN** the checker does not transfer its facts across that boundary or change the existing rules for unproved calls

#### Scenario: A small range completes before a later cold read
- **WHEN** the cold-prefix analysis reaches a checked exclusive `int32` or `int64` range with direct literal bounds representable at that width
- **THEN** the proof MAY follow the range; it MUST prove the operands in order, preserve the induction and body scopes and real early returns, and spend at most eight range iterations across the root
- **AND** the proof checks the complete bound against its remaining budget before entering; a possible early break is not an exception
- **AND** a reached break or continue MUST match the current checked loop identity and leave the iteration scopes before exiting or taking exactly one step, respectively
- **AND** its normal state participates in the existing cold-prefix proof, with an empty range contributing no body effects and a return exiting its function
- **AND** unsupported bounds, effects, transfers and budget exhaustion form unproved edges; the checker MUST NOT publish provisional root writes for an unproved path
