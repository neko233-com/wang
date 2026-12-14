## ADDED Requirements

### Requirement: One non-trapping typed byte lookup

`Bytes.TryGetOption(buffer: bytes, index: int64) -> Option<uint8>` MUST evaluate both arguments once in source order. It MUST check bounds before one byte read, return None outside the buffer and Some of the original unsigned byte inside it. It MUST NOT allocate a result or retain the buffer. Legacy Get and indexing MUST still trap on an invalid index.

#### Scenario: Read a byte or recover from truncated input
- **WHEN** a caller reads a present byte or an invalid signed index using Bytes.TryGetOption
- **THEN** the caller can exhaustively match an Option<uint8> in VM and native execution; zero does not compare equal to None.

#### Scenario: Reject unsupported types and denied modules
- **WHEN** the operation is called without a bytes receiver or compatible signed index, its result is erased or reused as another sum shape, or Bytes is disabled
- **THEN** ordinary checking or the relevant runtime module capability/pruning guard rejects the program instead of switching representations or taking a fallback path.
