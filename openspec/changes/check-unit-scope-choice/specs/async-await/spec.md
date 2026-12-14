## ADDED Requirements

### Requirement: Exclusive alternative parent sites deliver one bound observer

The isolated compiler SHALL authenticate the incoming driver graph, both exclusive launch sites and their operand identities, retained Arc child, immutable observer binding, Send and immediately paired Receive. Execution MUST preserve the selected linkage and user token without transferring task ownership to the receiver.

#### Scenario: Bound child completes

- **WHEN** the external target is released without cancellation
- **THEN** the scope SHALL drain the child, publish one real effect and restore the Arc count before completion is observed.

#### Scenario: Cancellation through either source

- **WHEN** the driver cancels the linked parent or the unlinked parent's actual token while its child waits
- **THEN** the dormant child SHALL wake as cancelled, publish no effect and release its retained owner without cancelling the external target.

#### Scenario: Substituted identity

- **WHEN** the callback, one branch, token, capture role, child binding or delivery operand no longer matches the certified edge
- **THEN** source and cold checks SHALL refuse the graph or the private execution guard SHALL stop before unsafe dispatch. No second start, unscoped fallback, fake handle or unbounded missing-publisher wait is permitted.
