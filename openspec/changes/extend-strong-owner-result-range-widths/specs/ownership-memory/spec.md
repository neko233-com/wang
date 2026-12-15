## ADDED Requirements

### Requirement: Local strong Result cleanup honors the checked range width
The default Win64 compiler SHALL apply the existing single-site local strong Result proof to a nonnested exclusive int32 or int64 range only when both source bounds are paired to exact checked operands. The existing comparison sign, body-entry poll, result carrier, replacement ownership, and lexical cleanup SHALL remain unchanged. Unsigned widths or otherwise unsupported shapes SHALL NOT gain eligibility through this rule.

#### Scenario: Range width does not change cleanup exits
- **WHEN** a proved range contains a single checked Result propagation after replacing a live local strong owner
- **THEN** successful iterations release only iteration owners before advancing, recoverable Err returns after releasing the current owners without advancing, and an empty range has no iteration cleanup

#### Scenario: Mixed or unsupported range is not a proof source
- **WHEN** the range does not have the same checked integer type at both endpoints or the result site is inside an unsupported loop
- **THEN** it does not gain the local strong Result proof
