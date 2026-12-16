## ADDED Requirements

### Requirement: Capture one checked immutable native root local

The sealed Win64 typed root MAY launch with a checked Int32 literal or read one preceding immutable local initialized by a checked Int32 literal. That declaration MUST be the first statement and the exact launch capture. Launch and await MUST remain adjacent, checked and unique. Mutable locals, computed captures and extra prelaunch statements MUST be refused.

#### Scenario: Read the one prelaunch Int32 local

- **GIVEN** a previously eligible global-free typed root and a first immutable local initialized to -2147483648
- **WHEN** the launch captures that exact local and is immediately followed by its checked await
- **THEN** the worker receives that signed Int32 exactly once

#### Scenario: Refuse wider capture shapes

- **WHEN** the local is mutable, the capture computes a new expression, or a statement separates launch from await
- **THEN** native admission refuses the root before generating an image

### Requirement: Use the observed Int32 as native process status

A sealed Win64 typed main MAY return Int32 only by directly returning its exact checked await result local after successful observation and retirement of its owned worker. Windows MUST receive those signed 32-bit status bits unchanged. Failure MUST NOT expose a successful result. Existing void forms remain supported; extra effects or computed returns MUST be refused.

#### Scenario: Return the actual awaited scalar

- **GIVEN** a sealed typed worker successfully produces -2147483643 and the owned worker is retired
- **WHEN** the eligible main directly returns the bound await result
- **THEN** the PE exits with signed status -2147483643, without printing the value

#### Scenario: Do not return a substitute or a failed observation

- **WHEN** main returns the capture or computes another expression instead of the awaited local
- **THEN** native admission refuses the root
- **AND** a legitimately admitted worker that fails cannot publish a successful program status
