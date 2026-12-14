## ADDED Requirements

### Requirement: Large native player PE layout

The x64 PE linker MUST size the relocation directory from the actual encoded page blocks. All section virtual spans MUST remain disjoint for engine binaries with more than 16 KiB of DIR64 entries. Preserve the fixed image base and stripped characteristic.

#### Scenario: Large renderer

- **WHEN** the native URP pipeline links a relocation table larger than the former fixed reservation
- **THEN** the import table remains intact and the resulting PE loads, executes its tests and writes a valid frame
