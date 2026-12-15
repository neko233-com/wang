## MODIFIED Requirements

### Requirement: Local scalar and strong-member record

A private non-generic local record (uint32 or Arc<int64>, then Arc<int64>) MUST own one strong reference per strong field per live copy. Acquire in declaration order and publish the complete value before releasing old fields, including self-copy. On recoverable failure release only the acquired prefix of the new value. Lexical exit MUST release each current strong field once in reverse order. Unproved uses MUST fail before execution.

#### Scenario: Copy and overwrite take separate paths

- **WHEN** one of two copies is overwritten on only one branch
- **THEN** the other copy retains its original fields, and both fallthrough and early return release exactly their current references

#### Scenario: Borrowed member is not raw storage

- **WHEN** an exact local member is used by Get or Downgrade
- **THEN** the read does not transfer ownership and a weak observer expires when the last strong copy leaves scope

#### Scenario: Unsupported placement

- **WHEN** a program extracts the member, supplies an unproved owner, passes the record across a function boundary, nests it or puts it in packed rows
- **THEN** checking rejects the source before it can be run

#### Scenario: Two fields retain the same source

- **WHEN** a stable local Arc initializes both fields and the record is copied
- **THEN** the original Arc and two records account for five strong references. Discarding each record removes two counts even though the handles are identical.

#### Scenario: Second initializer fails

- **WHEN** acquiring the second field during replacement fails on a recoverable path
- **THEN** the first acquired field is released once, the second is not owned, and the old record remains the destination for cleanup. No partial value is published.
