## ADDED Requirements

### Requirement: Private Windows deadlines complete scoped Task records

A test-only Windows monotonic deadline service SHALL complete a scoped Task via the existing terminal publisher with one logical drain ticket and no worker per deadline. It SHALL preserve FIFO order for equal deadlines, wake for an earlier registration or cancellation, and shut down when idle. This foundation SHALL NOT expose a Wang timer entry or enable a new production target.

#### Scenario: Many pending deadlines and a short future deadline

- **WHEN** the service multiplexes many far-future deadlines before an earlier deadline is registered
- **THEN** only one reactor SHALL be active, the earlier deadline SHALL not finish before its monotonic time, and the process SHALL regain its idle thread count after drain

#### Scenario: Inherited cancellation feeds the existing join path

- **WHEN** a parent scope is cancelled while its deadline child remains pending
- **THEN** that child SHALL publish a cancelled terminal outcome exactly once and any normal resumable waiter SHALL receive the existing false Task Join result without waiting for the deadline
