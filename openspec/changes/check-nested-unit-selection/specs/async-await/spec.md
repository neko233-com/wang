## ADDED Requirements

### Requirement: Nested Unit choices authenticate the visible initializer and the lexical join

The isolated compiler SHALL validate both ordered decisions in their actual lexical regions and bind each local read to the correct capture or declaration. A matching adjacency or slot bitmap alone MUST NOT authorize a child step.

#### Scenario: A same-named scalar is introduced inside an arm

- **WHEN** the outer true arm computes a replacement value and the inner true arm introduces another replacement
- **THEN** each initializer SHALL read the previous visible declaration before installing its own.
- **AND** the inner convergence SHALL see the outer-arm declaration, while the final root observations SHALL see the original root declaration.

#### Scenario: The true arm rejoins the root

- **WHEN** PC5 exits its lexical arm after its checked effects
- **THEN** only lexical scalar slots SHALL be retired and all root owners SHALL remain valid.
- **AND** a later root write SHALL use its checked slot even when lower scalar bits have been retired.

#### Scenario: The inner predicate or selected arm fails

- **WHEN** the predicate faults before publishing the selected PC or the selected arm faults after cloning an owner
- **THEN** no later arm or merge effect SHALL run, and committed and uncommitted owners SHALL each be released exactly once.

#### Scenario: Source and cached histories disagree

- **WHEN** a condition, ordered edge, read origin, initialized mask, helper, nominal projection or driver reference is no longer proved
- **THEN** validation SHALL refuse registration without converting the failure to a legacy Join.
