## ADDED Requirements

### Requirement: Full-width unsigned Result

Checked `Result<uint64, int32>` MUST preserve all unsigned Ok payload bits and exact signed Err values with a separate variant marker. Ordinary direct typed calls, locals, returns, same-type equality and exhaustive matches MUST use the private unboxed carrier. Existing packed sums and external boundary restrictions MUST remain unchanged.

#### Scenario: The zero payload does not determine the variant
- **WHEN** checked code constructs Ok with zero or any uint64 and Err with an arbitrary int32
- **THEN** VM and native preserve the variant and the selected payload through calls, equality and match bindings.

#### Scenario: Checked propagation repacks across shapes
- **WHEN** a checked existing Result.Try form receives a packed or split Result with a matching enclosing Err type
- **THEN** the operand evaluates once, Ok binds or returns its typed value, and Err returns in the enclosing representation after normal scope cleanup without executing the continuation.

#### Scenario: No unchecked layout escape
- **WHEN** code requests an unimplemented wide Result payload pair or tries to erase, aggregate or expose the private carrier
- **THEN** checking rejects the operation before execution.
