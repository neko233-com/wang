## ADDED Requirements

### Requirement: Compact symbols expose checked declaration metadata
The explicit ordinary symbols --json query MUST add a module_id joining the owning module in modules[].id and an is_public declaration visibility Boolean to each checked declaration row. It MUST retain private rows, existing fields, symbol IDs, ordering, and format. The default pretty query and stable symbols MUST be unchanged.

#### Scenario: An imported module contains both public and private declarations
- **WHEN** an agent inspects a checked two-module program using symbols --json
- **THEN** each reported declaration joins to its source module, public and private declarations have different visibility bits, and the existing checker still refuses direct cross-module calls to private functions.
