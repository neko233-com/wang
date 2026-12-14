## ADDED Requirements

### Requirement: Extended relocation counts in Windows x64 COFF
The native linker SHALL consume COFF input sections with more than 65,535 relocations without truncation, without interpreting the overflow marker as a symbol reference, and without changing project source, API or the PE image base.

#### Scenario: Large section
- **WHEN** a section sets IMAGE_SCN_LNK_NRELOC_OVFL and NumberOfRelocations is 0xffff
- **THEN** read the 32-bit total record count from the first record, skip that record and retain every real relocation in order

#### Scenario: Legacy section
- **WHEN** the flag is clear
- **THEN** use the ordinary count, including 0xffff, without skipping the first record

#### Scenario: Invalid extended table
- **WHEN** the marker is truncated, inconsistent or extends past the object
- **THEN** fail with an object and section diagnostic before allocating the claimed relocation vector
