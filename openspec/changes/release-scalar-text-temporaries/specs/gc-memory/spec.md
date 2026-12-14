## ADDED Requirements

### Requirement: Native temporary text after scalar reads

After a successful checked string comparison (`==`, `!=`, `<`, `<=`, `>`, `>=`) or a scalar string method (`Len`, `Contains`, `StartsWith`, `EndsWith`, `IndexOf`), the native backend MUST release each direct, freshly materialized string operand exactly once. Eligibility requires a checked string type, a direct text or non-destructive string addition producer, and a matching current-statement ownership entry. Release MUST follow the final read and MUST NOT depend on the truth of its result.

#### Scenario: A scalar does not retain its operands
- **WHEN** a comparison or search reads temporary operands and yields a boolean or integer, including a false result or a miss
- **THEN** it MUST preserve the scalar result and consume each eligible ownership entry once
- **AND** doubling a bounded workload that only adds such temporaries MUST increase allocation activity without increasing the final logical allocation-minus-free count

#### Scenario: A borrowed or indirect input is not a disposable temporary
- **WHEN** a local, parameter, field, view, function result or repeated reference participates in such a read
- **THEN** the backend MUST NOT infer ownership from string type, pointer equality or a previous use alone
- **AND** aliases and stored values MUST remain readable with their original contents after subsequent allocations
