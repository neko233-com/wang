## ADDED Requirements

### Requirement: Checked register while guards and lexical loop edges

Eligible synchronous scalar helpers SHALL execute typed Bool while guards and their bodies in the private register VM. Each iteration SHALL execute the guard from its header, observe ordered effects and branch on a fresh verified Bool. A private backedge SHALL target the designated guard header, not an arbitrary instruction. The proof SHALL check definite writes at all joins and prohibit bypass into the condition or body.

#### Scenario: Guard evaluation and loop transfers

- **WHEN** an eligible while guard reads mutable scalar locals or calls checked scalar helpers
- **THEN** source, checked archive and native execution evaluate the condition once per attempted iteration in short-circuit order, including the final false check unless a prior break or return exited.
- **AND** nested counted and while loops resume or exit only their checked lexical destinations.

#### Scenario: Guard failure

- **WHEN** a checked scalar operation traps in a subsequent guard evaluation
- **THEN** earlier effects remain visible, but later guard operands, body effects and iterations do not run or replay.

#### Scenario: Guard path not proven

- **WHEN** private instructions can bypass the guard, reuse a stale condition, cross loop regions or read a register missing a reaching write
- **THEN** verification rejects that program before dispatch.
- **AND** unsupported source and excluded modes remain on the existing typed structured path.
