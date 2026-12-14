## ADDED Requirements

### Requirement: Resume only the selected Unit arm

An opt-in self-linked Win64 program SHALL run the checked condition once, arm exactly its selected Task and converge once, using the existing frame and ownership protocol.

#### Scenario: Retained owner branch

- **WHEN** the branch carries a retained Arc and observes the first Task again at convergence
- **THEN** only its three root spills survive, no lexical arm clone escapes, and normal completion, failure or cancellation restores the owner baseline

#### Scenario: Four independently gated Tasks

- **WHEN** the branch selects either arm and waits for its fourth captured Task
- **THEN** the inactive target has no waiter or signal, the dormant observer owns no active worker, and the selected arm alone reaches convergence

#### Scenario: Mismatched proof or route

- **WHEN** a worker, capture type, ordered arm, site, mask, width or permitted transition disagrees with the checked graph
- **THEN** the compiler rejects the mismatched input or the runtime refuses the malformed registration or transition before observing an unauthorized target
