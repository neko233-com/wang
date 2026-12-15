## ADDED Requirements

### Requirement: Local scalar and strong-member record

An ordinary private non-generic value record with fields uint32 then Arc<int64> MUST own one strong reference per live local copy. Construction MUST evaluate in declaration order. Replacement MUST acquire before releasing, including self-copy. Lexical exit MUST release the current member exactly once. Unproved uses MUST fail before execution.

#### Scenario: Copy and overwrite take separate paths

- **WHEN** one of two copies is overwritten on only one branch
- **THEN** the other copy retains its original tag and payload, and both fallthrough and early return release exactly their current references

#### Scenario: Borrowed member is not raw storage

- **WHEN** an exact local member is used by Get or Downgrade
- **THEN** the read does not transfer ownership and a weak observer expires when the last strong copy leaves scope

#### Scenario: Unsupported placement

- **WHEN** a program extracts the member, supplies an unproved owner, passes the record across a function boundary, nests it or puts it in packed rows
- **THEN** checking rejects the source before it can be run
