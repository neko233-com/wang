## ADDED Requirements

### Requirement: Scoped recoverable Int32 task observation

The stock Windows x64 MSVC fresh source VM MAY admit one direct immutable `Task.JoinResult(ticket)` for an eligible single `Task<int32>` launch in main. It SHALL produce the existing checked `Result<int32, int32>` type. Only an uncancelled, authenticated retired rejection from the exact authored `Assert(false)` edge SHALL become `Err(1)`. This value denotes that authored rejection only. The normal result SHALL become `Ok(payload)` with the exact signed Int32 payload. No numeric sentinel SHALL indicate success or failure.

#### Scenario: Authenticate and select the authored rejection

- **GIVEN** the qualifying worker reaches its exact checked `Assert(false)` and wins terminal publication before cancellation
- **WHEN** the original root consumes the exact packet after worker body and receipt retirement
- **THEN** the original checked exhaustive result match selects `Err(1)`
- **AND** the owning CLI MUST prove physical pool retirement before reporting a successful process result

#### Scenario: Remain a hard failure

- **GIVEN** cancellation won before publication, worker failure is not the claimed authored edge, packet or ownership proof is invalid, or bounded observation/retirement fails
- **WHEN** the stock root handles the failed observation
- **THEN** it MUST NOT construct an Err payload for source recovery
- **AND** it SHALL retain the original CLI ownership cleanup and debt reporting behavior

#### Scenario: Do not mint authority from another route

- **GIVEN** the syntax appears in native, archive, hosted or reopened execution, or outside the single checked stock pair and exact result match
- **WHEN** checking or admitting that route
- **THEN** it MUST refuse without selecting a legacy fallback
- **AND** legacy Boolean Join and regular typed await remain unchanged.
