## ADDED Requirements

### Requirement: Checked Int32 column byte windows
`column_window(column,start,count)` MUST check exact backing size and the chosen column's half-open row range before offset arithmetic. The result MUST be two int32 byte offsets in a value of logical size 8/alignment 4. Empty end ranges are valid; invalid ranges MUST report an error and never masquerade as a valid empty window. Raw byte APIs and ownership are unchanged.

#### Scenario: A raw in-bounds range crosses a column
- **WHEN** start and count cross into the next column even though the underlying byte buffer has those bytes
- **THEN** the checked window is rejected before arithmetic and raw Bytes/Sub behavior is unaffected.

#### Scenario: Same-table shared subview
- **WHEN** a valid window is passed to the same table's View/Sub
- **THEN** mutations are visible through overlapped views and table reads without copying the packed bytes.

#### Scenario: A valid empty end window
- **WHEN** count is zero and start equals the row count in an existing column
- **THEN** both offsets are the end byte of that column, producing a valid empty view.
