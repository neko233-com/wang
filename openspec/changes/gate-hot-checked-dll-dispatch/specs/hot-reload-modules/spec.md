## ADDED Requirements

### Requirement: Provisional preserving loads cannot dispatch checked DLL imports

The VM SHALL reject a checked DLL-bound call reached by a provisional preserving initializer before loading a library, resolving an export, or invoking foreign code. The rejection SHALL carry `E_HOT_RELOAD_UNCOMMITTED_FOREIGN_CALL`. Cold and committed execution SHALL retain the checked DLL import behavior.

#### Scenario: Provisional initialization reaches a checked DLL import

- **WHEN** a preserving VM candidate reaches a checked DLL import
- **THEN** the VM SHALL refuse the call before binding or dispatch, even when the declared library is unavailable
- **AND** the prior generation, hot state, and reload count SHALL remain unchanged

#### Scenario: Checked DLL import is only reached after commit

- **WHEN** a preserving candidate declares a DLL import but does not reach it until ordinary committed execution
- **THEN** the declaration SHALL NOT prevent publication, and the later call SHALL use the existing checked import adapter
