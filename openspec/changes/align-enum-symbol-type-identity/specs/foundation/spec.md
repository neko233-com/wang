## ADDED Requirements

### Requirement: Enum declaration and signature type identity

In `wang-symbols/1`, an enum declaration's `type_id` MUST be the same checked type key that a reference to that declaration uses in a function signature. The existing declaration kind, `symbol_id`, module qualification and source range MUST remain unchanged.

#### Scenario: Named payload enum in both signature positions
- **WHEN** a synchronous function accepts and returns a named payload enum
- **THEN** both positions use the declaration's `payload-enum` type key and its symbol kind remains `enum`

#### Scenario: Distinct declarations with the same short name
- **WHEN** two imported source modules declare named payload enums and the entry declares an integral enum with the same short name
- **THEN** each declaration retains its own module-qualified type key even if unused
- **AND** the integral declaration retains the `enum` type category

#### Scenario: Invalid payload declaration
- **WHEN** the checker rejects an unsupported payload lane
- **THEN** the query reports the original source diagnostic instead of synthesizing a usable declaration
