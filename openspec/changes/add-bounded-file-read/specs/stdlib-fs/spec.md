## ADDED Requirements

### Requirement: R21-bounded-byte-read — Read an owned byte asset within a caller budget

On the Windows interpreter and default Win64 MSVC native backend, `fs.read_byte_buf_limited(path: string, max_bytes: int64) -> BoundedByteRead` SHALL accept only a string path and signed int64 budget (including integer literals checked as int64), require read and traverse capabilities under the existing sandbox policy, and read an existing checked plain file from one held handle. It SHALL consume at most the budget plus a one-byte EOF probe and SHALL return complete owned bytes on success or no payload on failure. The existing unbounded reads SHALL retain their contracts.

#### Scenario: Succeed at exact EOF

- **WHEN** a permitted file ends at or before the supplied budget, which is between 0 and 1,048,576 inclusive
- **THEN** the result SHALL have `ok == true` and returned bytes SHALL match the entire input, including NUL and arbitrary byte values; an empty file with a budget of zero SHALL succeed.

#### Scenario: Refuse excess and invalid budgets separately

- **WHEN** a permitted file contains an additional byte after the budget
- **THEN** the result SHALL report `LimitExceeded`, expose empty bytes, and not continue reading the file.
- **WHEN** a caller with read capability supplies a negative budget or one above 1,048,576
- **THEN** it SHALL report `InvalidLimit` without opening the file or returning data.

#### Scenario: Refuse missing authority

- **WHEN** an otherwise admissible request lacks read or traverse capability
- **THEN** it SHALL report `PermissionDenied`, check read first, and expose no file data.

#### Scenario: Discard partial reads after an I/O failure

- **WHEN** an I/O error occurs during the read or final EOF probe
- **THEN** the already collected bytes SHALL NOT be exposed as a successful or partial payload.
