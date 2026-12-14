## ADDED Requirements

### Requirement: Preserve the external timer Task at a nominal Unit start

The opt-in Win64 backend SHALL evaluate the certified root timer once, admit the checked single-PC observer only for that exact Task, and dispatch according to its real published terminal.

#### Scenario: Delivered before or after registration

- **WHEN** the checked timer finishes before or after the observer is installed
- **THEN** the existing scheduler delivers Ready, Cancelled or Failed exactly once and releases the ticket once
- **AND** a checked final discarded result still participates in drain

#### Scenario: Deadline failure identity

- **WHEN** a genuine timer has a range, capacity or service failure
- **THEN** its failure code remains on that timer and the observer receives Failed, not a cancellation or invented success
- **AND** ordinary parent aggregation does not acquire the timer's own code

#### Scenario: Reject a wrong operand or owner

- **WHEN** a start is unproved, repeated, scoped incorrectly, uses a different handle, or names a timer created under a worker even after its parent pointer clears
- **THEN** no external observation ticket is created and no task ownership is transferred

#### Scenario: Stop only the observer

- **WHEN** an observer is cancelled while its independent timer is pending
- **THEN** only that ticket retires and the timer remains independently cancellable
