## ADDED Requirements

### Requirement: Closed composition of scoped Unit ownership proofs

The isolated Windows implementation SHALL require the checked mode calls, failure observer, ancestor observer and unjoined terminal drain to partition a single root into disjoint verified roles. Equal capture layouts SHALL NOT confer launch or delivery authority.

#### Scenario: The complete ordered root is checked

- **WHEN** the mode driver is called directly with 0, 1 and 2, followed by the two verified zero-argument observers and the terminal drain
- **THEN** the checker SHALL account for exactly six typed starts and continuations, preserving the original launch, publication and cleanup obligations.

#### Scenario: A different role borrows or loses a credential

- **WHEN** a driver is reordered, omitted or duplicated, a worker is aliased, an effect is changed or a cached role no longer agrees with its checked body
- **THEN** the implementation SHALL refuse the unsupported composition or invalidate the stale certificate, without granting an equivalent-layout fallback.

### Requirement: Observe function return independently of final drain

The test-only VM witness SHALL use the unmodified composed fixture and an actual nested delivery. A source trace alone SHALL NOT authorize a return claim.

#### Scenario: A nested leaf is held across entry return

- **WHEN** the real first-PC Completed wake of the terminal leaf is held until the Wang main function has returned
- **THEN** the scheduler SHALL still own one resumable ticket with three live tasks and two live parent links, and the leaf body SHALL remain unfinished.

#### Scenario: The real delivery is restored

- **WHEN** that same queue item is returned and the scheduler drains
- **THEN** all 23 tasks SHALL be terminal, with no remaining parent links, pending jobs or resumable slots. The leaf SHALL have finished without cancellation or failure.
