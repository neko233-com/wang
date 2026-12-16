## ADDED Requirements

### Requirement: Literal Boolean arm selection in checked scalar register lowering

For a checked scalar match of at most 16 arms, the register lowerer MAY select the first result using an inert Boolean literal subject, Boolean literal or wildcard patterns and inert literal guards. A guard on an impossible pattern is not evaluated. An eligible unknown guard MUST retain the existing lowering path. All source arms MUST still be checked.

#### Scenario: An unreachable trap does not block shared lowering
- **GIVEN** a checked scalar loop containing a literal match with an unselected division or call
- **WHEN** the lowerer proves an exact selected result
- **THEN** the shared graph runs that result without emitting the unselected operation

#### Scenario: A matching dynamic guard retains runtime effects
- **GIVEN** a literal subject with a matching arm whose guard is dynamic
- **WHEN** the match is compiled
- **THEN** normal source-order guard and fallthrough behavior remains intact
