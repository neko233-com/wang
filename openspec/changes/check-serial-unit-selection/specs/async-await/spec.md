## ADDED Requirements

### Requirement: Two successive Unit decisions authenticate their own deliveries

The isolated compiler SHALL distinguish two ordered, non-nested root decisions and authenticate each lexical wait site, captured operand, predicate and initialized spill prefix. A repeated task handle MUST NOT authorize a repeated wake.

#### Scenario: A second decision revisits the first slot

- **WHEN** the first arm converges at the second selection
- **THEN** the graph SHALL await a new delivery on the first slot, negate the newly projected value for the second predicate, and register only the resulting arm.

#### Scenario: A predicate faults with uncommitted locals

- **WHEN** the second predicate fails after evaluating the later retained clone and subtotal
- **THEN** the graph SHALL not commit the next epoch, enter a second arm or execute convergence effects.
- **AND** committed and temporary owners SHALL each be released once, preserving terminal cancellation priority.

#### Scenario: Reachability is unchanged but the checked program differs

- **WHEN** a truth edge, projection ID, phase marker, owner, cleanup helper, short-circuit operand or invocation edge no longer matches the checked program
- **THEN** validation SHALL reject it even if packed target and adjacency words are unchanged.
