## ADDED Requirements

### Requirement: Explicit local resource partition index enrollment

The producer MUST use a caller-pinned bounded direct plan with explicit
namespace, exact ordered intervals, stable IDs and child receipt/root pins.
Admission MUST finish before opening the destination. It MUST validate
declared child receipts, persisted roots and child bounds without reading
payload. It MUST publish the canonical index at its immutable digest leaf
only; exact existing bytes may be reused and conflicting bytes MUST NOT be
overwritten.

#### Scenario: The same pinned input is enrolled twice

- GIVEN two explicit valid children and no matching initial index
- WHEN the same exact plan is enrolled again
- THEN the reproducible content-addressed index uses the same file and no new write
- AND independently pinned read-only reopen needs neither writer nor children

#### Scenario: Invalid plan or conflicting leaf

- GIVEN an invalid plan pin, wrong child scope, or conflicting immutable leaf
- WHEN enrollment is attempted
- THEN it refuses without an index success and does not replace the existing leaf
