## ADDED Requirements

### Requirement: Column-oriented int32 storage
The Wang soa library MUST keep each int32 column contiguous and reject vector access spanning two columns.

#### Scenario: Partial last block
- **WHEN** four lanes would exceed the end of a column
- **THEN** the library fails before writing any lane.
