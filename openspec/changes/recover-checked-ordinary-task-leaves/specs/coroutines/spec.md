## ADDED Requirements

### Requirement: Checked ordinary leaf Task recovery
A checked ordinary Windows x64 MSVC Task launch of a named synchronous Wang leaf
without captures MUST keep an unlinked Task and use its proven failure exit. The
exit MUST release initialized ownership before it publishes Failed. An
unproven launch site MUST NOT opt its worker into this recovery.

#### Scenario: Ordinary observer sees a checked leaf failure
- **WHEN** a proven leaf executes a direct Panic or fails a checked Assert after initializing a supported Arc
- **THEN** VM and default PE run the established cleanup, skip later work, publish Failed and permit the caller to observe false from Join

#### Scenario: Ordinary failed child is not linked
- **WHEN** a successful scoped parent explicitly joins its checked ordinary failed child
- **THEN** the child is Failed and the parent can finish normally without accruing that child's failure

#### Scenario: Unproved invocation stays outside recovery
- **WHEN** the same function is called directly or enters through a launch site not authorized by the checker
- **THEN** that invocation does not gain checked ordinary recovery
