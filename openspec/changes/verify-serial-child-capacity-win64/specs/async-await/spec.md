## ADDED Requirements

### Requirement: Real private Win64 serial capacity control
The Win64 S3 capacity probe SHALL use normal registration and terminal
publication without writing scheduler counters, flags or result slots.

#### Scenario: Second linked child reaches capacity
- **WHEN** the first actual child has returned and 255 additional dormant Join registrations fill capacity with the parent
- **THEN** a real failed child is observed once at PC2 without a second producer callback, and the parent fails without cancellation

#### Scenario: Retire the bounded workload
- **WHEN** the parent finishes and each independent reservation is cancelled
- **THEN** every reservation receives only one release callback before the target is signalled, all tickets drain and only completed process-lifetime handles remain
