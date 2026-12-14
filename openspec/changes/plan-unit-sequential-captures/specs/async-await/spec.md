## ADDED Requirements

### Requirement: Authenticated two-site captured Unit observation

The isolated typed compiler SHALL use one scoped observer and the existing checked continuation graph for two consecutive captured Unit waits. The first and second wait MUST use distinct checked sites even when their Task handles refer to the same target. The VM and Win64 route MUST NOT replay a prior body, reinterpret a terminal as a boolean or reuse a spill as a delivery channel.

#### Scenario: Repeated handle, separate deliveries

- **WHEN** an observer binds the same completed Task to its first and second captures
- **THEN** each checked PC SHALL receive exactly its own terminal once, the first-step side effect SHALL occur once, and a late or duplicate delivery SHALL NOT schedule another body.

#### Scenario: Cancellation and failure at a transfer

- **WHEN** cancellation arrives while parked at the second site or arithmetic fails on either side of the transfer
- **THEN** only initialized locals and committed spills SHALL be released, the hidden continuation SHALL NOT resume after cancellation, and later operands SHALL NOT run after failure.

#### Scenario: Release and private control separation

- **WHEN** the callback receives a release ticket or a control incompatible with the checked route, site or mask
- **THEN** release SHALL execute only cleanup, and an invalid control SHALL fail without invoking a body or modifying any spill.

#### Scenario: Dropped handle

- **WHEN** main drops the handle after starting an observer that subsequently parks on the second target
- **THEN** exiting main SHALL drain the same observer scope and preserve the terminal ordering of the original control.
