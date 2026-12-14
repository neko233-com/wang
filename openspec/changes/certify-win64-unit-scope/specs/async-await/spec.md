## ADDED Requirements

### Requirement: Certify the private scoped Unit handoff on Win64

The gated backend SHALL bind the checked parent and exactly one registered child to their proven launch, Send and Receive sites. It SHALL NOT grant a cached entry point or a missing task context authority to launch an unowned observer.

#### Scenario: Parent waits for its sole child

- **WHEN** the observer parks on an independent target and the parent returns after handing off the observer
- **THEN** the parent stays unfinished with one child and no parked worker lease, and cancels or completes only after the child drains

#### Scenario: Missing dispatch or publication

- **WHEN** the checked task cannot dispatch, cannot enter TLS or exits without publishing its child
- **THEN** the owner rejects before blocking or receives a closed private handoff, an unpublished observer is revoked and the external dependency remains independent

#### Scenario: Saturated queue

- **WHEN** the checked observer reaches the existing scheduler's admission bound
- **THEN** its valid Failed handle is published once, linked failure propagates to its parent and the frame is released once

#### Scenario: Unauthorized caller or duplicate

- **WHEN** a root, ordinary task or detached worker attempts a scoped child, or a certified parent attempts to register or send twice
- **THEN** no second child or handoff value is published
