## ADDED Requirements

### Requirement: TN1 Sealed native Int32 entry

Only a sealed Win64 x64 MSVC no-plugin freestanding self-linked console EXE MAY admit the checked typed root. It MUST use the dedicated typed startup and one checked global-free direct main launch/await pair. Ordinary EXEs MUST retain ordinary startup; typed sites MUST NOT fall back to Boolean Join or the old worker ABI.

#### Scenario: Qualified native root selects its dedicated entry

- **GIVEN** a sealed uncached host source with one immutable `Task<int32>` launch, one int32 capture and one later immutable await
- **WHEN** the executable is checked and self-linked for the qualified freestanding Win64 route
- **THEN** the typed startup owns the single checked identity-return worker and the ordinary startup selection is unchanged for ordinary programs

### Requirement: TN2 Retired worker before delivery

The typed owner MUST wait for the original OS worker handle to signal and successfully close it before delivery. Only a Completed tag MAY carry signed int32; any failure, cancellation, timeout or invalid state MUST yield no value. Observation and cleanup MUST be bounded.

#### Scenario: A terminal flag is not retirement

- **GIVEN** the worker has published a result but still owns its original thread handle
- **WHEN** the typed root observes it
- **THEN** the root does not expose the result before that handle signals and is successfully closed

#### Scenario: The checked failure or timeout path has no value

- **GIVEN** the supported worker checks Assert(false) before its return, or the two-second wait expires
- **WHEN** the owner observes and drains with the separate bounded grace period
- **THEN** the result remains unavailable and failure cannot masquerade as an int32 or as successful worker retirement

### Requirement: TN3 Unqualified native routes refuse

Archive, hosted, plugin, GUI, incremental, pruned, fast and explicit other-target routes MUST refuse the typed native profile before emission. An ordinary Build, checked Arc, cached object or source VM grant MUST NOT substitute for the sealed native source packet.

#### Scenario: Unsupported route never emits the typed program

- **GIVEN** the exact typed-task source is sent to an unqualified executable or archive route
- **WHEN** it is checked for that consumer
- **THEN** it is rejected before typed image emission or archive installation
