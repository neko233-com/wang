## ADDED Requirements

### Requirement: Private dual-acknowledgement IOCP retirement

The private Windows VM and freestanding probes MUST retain each accepted kernel read or write descriptor until that operation is positively acknowledged, and only then retire the single Task ticket. The same reactor MUST own write offers, deadlines, cancellation, and fault draining without blocking a Wang worker or spawning additional per-wait threads.

#### Scenario: Exactly one delayed byte

- **GIVEN** a private one-byte read that was genuinely held by the kernel
- **WHEN** a first write offer queues an independently pinned descriptor for the reactor to submit and a second offer is attempted
- **THEN** the second offer is refused without another write and success is published only after both completions, regardless of packet order
- **AND** cancellation accepted before terminal Task publication suppresses the byte even if both kernel packets had succeeded

#### Scenario: Issuer exits without cancelling kernel operations

- **GIVEN** a scoped worker creates 31 private owned reads then returns
- **WHEN** the private runtime keeps the kernel operations pending using only the reactor thread
- **THEN** all the reads still hold their scope tickets and the 32-request admission cap rejects a 33rd operation before setup
- **AND** a real kernel abort without accepted Task cancellation yields I/O failure, not a false cancelled Task

#### Scenario: Scope deadline and fault retirement

- **GIVEN** privately owned requests whose Windows event handles are attached separately from the completion port
- **WHEN** an unsignalled request preempts a later deadline and reaches its own deadline, or the reactor deliberately closes its ordinary completion port
- **THEN** the reactor cancels outstanding operations, retains all pinned memory until kernel acknowledgement including the port-independent event path, and completes each Task once with the corresponding reason
- **AND** actual inherited cancellation remains distinct from timeout or port failure, while a subsequent operation can restart one idle reactor
- **AND** the focused Windows harness verifies exact physical thread/handle drain without changing default COFF or exporting the probe.