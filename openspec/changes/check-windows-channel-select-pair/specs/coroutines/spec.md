## ADDED Requirements

### Requirement: A checked Windows channel pair observes readiness and structured cancellation

Channel.Select SHALL accept exactly two direct Channel operands of the same concrete integer payload type and evaluate each once. Supported Windows VM and self-linked PE SHALL return the first ready index without consuming data; a closed channel is ready. A root caller or checked fallible Task may block on the shared notification without spawning a thread. Other active workers SHALL return -1 before blocking.

#### Scenario: Two ready channels, alias or closed channel

- **WHEN** both source choices are ready at a coherent snapshot, or both choices name one ready channel
- **THEN** selection SHALL return index 0 from that snapshot and SHALL NOT consume either channel

#### Scenario: Caller scope cancelled during actual wait

- **WHEN** direct or inherited cancellation is published while neither channel is ready
- **THEN** the existing awaiting frame SHALL exit through its checked cleanup without returning an index, without externally releasing either channel, and with cancellation distinct from failure

#### Scenario: Unsupported shape or execution mode

- **WHEN** the given operands are erased, dynamically sized, incompatible or non-integer, or the chosen mode is not supported
- **THEN** checking or build/load preflight SHALL refuse, without substituting arbitrary-array or polling behavior
