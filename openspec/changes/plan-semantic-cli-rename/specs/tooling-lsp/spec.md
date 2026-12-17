## ADDED Requirements

### Requirement: Checked local CLI rename plan

The rename command MUST use the admitted compiler graph to resolve a
source-written free function and direct callers rather than searching for
the selected spelling. It MUST return one versioned preview containing
exact local file identities, UTF-8 byte ranges, expected old tokens and
replacement text. It MUST NOT write inputs or run project code, Git or hooks.

#### Scenario: Select an aliased direct call

- **WHEN** an agent selects the name after a file alias in a valid checked graph
- **THEN** the plan includes its exact declaration and checked direct calls
- **AND** same-spelling functions belonging to another module, aliases, strings and comments are left alone

#### Scenario: Unsafe plan cannot be proved

- **WHEN** the source graph is invalid, a prior snapshot is stale, a loaded source expression may refer to the old name without an exact checked site (such as an uninstantiated template), or the binding or complete overlay cannot be proved
- **THEN** the command refuses with a bounded diagnostic and no partial edits
- **AND** no earlier successful plan or external dependency content is used as authority
