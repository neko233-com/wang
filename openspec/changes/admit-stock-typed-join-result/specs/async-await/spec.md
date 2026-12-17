## ADDED Requirements

### Requirement: Scoped recoverable Int32 task observation

The stock Windows x64 MSVC fresh source VM MAY admit direct immutable `Task.JoinResult(ticket)` observations for eligible serial `Task<int32>` launches in main. It SHALL produce the existing checked `Result<int32, int32>` type. Only an uncancelled, authenticated retired rejection from the exact authored `Assert(false)` edge SHALL become `Err(1)`. This value denotes that authored rejection only. The normal result SHALL become `Ok(payload)` with the exact signed Int32 payload. No numeric sentinel SHALL indicate success or failure.

#### Scenario: Authenticate and select the authored rejection

- **GIVEN** the qualifying worker reaches its exact checked `Assert(false)` and wins terminal publication before cancellation
- **WHEN** the original root consumes the exact packet after worker body and receipt retirement
- **THEN** ordinary checked matching may select the `Err(1)` branch
- **AND** the owning CLI MUST prove physical pool retirement before reporting a successful process result

#### Scenario: Remain a hard failure

- **GIVEN** cancellation won before publication, worker failure is not the claimed authored edge, packet or ownership proof is invalid, or bounded observation/retirement fails
- **WHEN** the stock root handles the failed observation
- **THEN** it MUST NOT construct an Err payload for source recovery
- **AND** it SHALL retain the original CLI ownership cleanup and debt reporting behavior

#### Scenario: Compose through idle checked control

- **GIVEN** the first serial observation has retired its exact observer
- **WHEN** ordinary checked matching or if/else selects an int32 capture for another checked pair
- **THEN** both branch arms MUST preserve empty observer custody, and the later launch MUST consume the checked local capture
- **AND** a hard failure from the first observation MUST stop execution before the later offer
- **AND** an early normal exit or ordinary control while a ticket is live MUST be refused

#### Scenario: Close nested lexical owner blocks

- **GIVEN** a stock source root enters an explicit lexical block with no live observer
- **WHEN** it binds a local typed offer and its recoverable observation
- **THEN** both SHALL occur in the same block; only empty custody may cross its boundary
- **AND** straight-line nested blocks and later ordinary typed await reuse the same original owner
- **AND** an enclosing or nested wait on another block's ticket, a return from the owner block, or an alternative branch borrowing the enclosing ticket SHALL be refused

#### Scenario: Select a closed conditional owner arm

- **GIVEN** a checked condition whose alternative arms each own distinct source task rows and have no pending observer at entry or normal merge
- **WHEN** the original scoped VM executes its checked branch
- **THEN** only that exact condition and selected arm may introduce task publications; the other arm is not queued
- **AND** a later common launch observes only the ordinary scalar produced by the selected arm
- **AND** a hard failure in the selected arm MUST close the original scope and prevent a common subsequent offer
- **AND** no branch may merge a live observer, skip the required later offer by normal return, or pass an affine handle to an outer scope

#### Scenario: Repeat a closed typed owner range

- **GIVEN** original lowered signed half-open bounds and a checked non-escaping turn of typed source actions
- **WHEN** the VM runs the bounded range with the evaluated signed endpoints
- **THEN** every backedge MUST observe empty custody before authorizing the next turn
- **AND** equal or descending endpoints MUST make no loop offers; the upper endpoint, including a signed maximum, is excluded
- **AND** the original common continuation may resume only after exact empty-custody exit
- **AND** the root MUST enforce one shared limit of 32 typed turns, refusing unsafe/exhausted ranges with hard `E_TYPED_TASK_RANGE_BUDGET` before another offer
- **AND** hard observation/ownership/cancellation failure MUST stop the loop and later common offers under existing root cleanup
- **AND** unchecked calls or writes, `while`, jumps, early exits, unsigned/inclusive bounds and pending tickets across a turn MUST remain outside this route

#### Scenario: Do not mint authority from another route

- **GIVEN** the syntax appears in native, archive, hosted or reopened execution, or outside the checked serial stock ownership region
- **WHEN** checking or admitting that route
- **THEN** it MUST refuse without selecting a legacy fallback
- **AND** legacy Boolean Join and regular typed await remain unchanged.
