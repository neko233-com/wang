## ADDED Requirements

### Requirement: T1 Owned Int32 task result in one-shot source

Only a sealed Windows x64 MSVC one-shot source VM MAY admit the typed route. Its global-free direct main MUST bind exactly one explicitly annotated `Task<int32>` launch and one later immutable await result in the same main body. The launch MUST name a checked async worker taking one immutable `int32` and declaring an `int32` return. The first worker body MUST return that argument, optionally after the exact checked `Assert(false)` failure operation. No ordinary producer may be mixed into this typed root. A legacy `Task` MUST preserve Boolean Join behavior and MUST NOT erase a non-void async result.

#### Scenario: Source root observes the exact owned result

- **GIVEN** an eligible fresh source root with one direct checked identity worker and a concrete int32 capture
- **WHEN** the root executes its annotated launch and subsequent await bindings
- **THEN** the capture evaluates once and the root obtains the exact int32 value from the completed owned worker

#### Scenario: A failed worker does not publish an integer

- **GIVEN** the admitted worker executes checked Assert(false) before its return
- **WHEN** the root awaits its terminal outcome
- **THEN** it receives failure rather than a value, and ownership is retired under the root drain contract

#### Scenario: Existing status-only task use does not acquire typed behavior

- **GIVEN** a value-returning async worker is passed to an uncontextual or status-only launch
- **WHEN** the source is checked
- **THEN** the attempt is rejected and ordinary status-only tasks retain Boolean Join

### Requirement: T2 Refusal when typed execution is unavailable

The consumer MUST refuse this route before initialization, capture effects, worker admission, install or native emission when the exact checked one-shot source grant is missing. The grant MUST NOT be reconstructed from a public checked project, an archive, or native metadata.

#### Scenario: Cold, native or other unqualified consumers refuse

- **GIVEN** a well-formed typed-task source supplied to archive encode or decode, native, embed, watch/hot, another host, or an untagged project executor
- **WHEN** the consumer validates the program
- **THEN** typed execution is refused without selecting a legacy void or Boolean fallback
