## ADDED Requirements

### Requirement: Cold interface receivers from guarded Boolean matches

A checked local interface binding from a Boolean match of at most 16 literal or wildcard arms SHALL include every reachable method owner when selected results are proved direct class constructions. An unknown guard MUST retain selection and fallthrough; a proved false guard MUST not select its result. Existing subject and guard effects MUST remain ordered before the method read.

#### Scenario: Guarded and fallback classes are both considered
- **GIVEN** a cold call reads a local interface receiver from a Boolean match with an unknown guard and a covering fallback
- **WHEN** either reachable result's exact method reads a later-required global
- **THEN** the initializer is rejected with E_GLOBAL_INIT_ORDER

#### Scenario: Constant branch proof excludes only unreachable results
- **GIVEN** all selected method owners read ready state and an unreachable result would read later state
- **WHEN** the initializer is checked
- **THEN** the selected owners are accepted without changing normal interface dispatch
