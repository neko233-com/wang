## ADDED Requirements

### Requirement: Cold continuation recheck

A cold-loaded Wang archive containing a checked resumable worker SHALL
reconstruct wait operands and live spills from its own source and checked
executable body, not trust a plan from another build.

#### Scenario: Capture order changes without changing package identity

- **WHEN** archive source reverses two captured wait targets and uses the instance Await alias
- **THEN** the new checked sites select the reversed Task slots, preserve the live boolean and retained Arc, and leave the old checked project unchanged

#### Scenario: An ordinary boolean replaces a wait

- **WHEN** the first or second checked join operand is replaced with a non-Task boolean expression
- **THEN** the loader rejects the unproved continuation before installation
