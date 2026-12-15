## ADDED Requirements

### Requirement: Match checked archive packages across synthetic folder moves

During a preserving VM swap the loader MUST NOT pair package-owned hot declarations merely because both modules occupy the same synthetic archive path. A moved package MAY retain state only with a one-to-one, direct checked entry binding in both generations, identical relative entry and file names, identical checked internal file edges and identical source bytes for every checked file in that package. The binding is the original package import key, not its local alias or module number. This correspondence MUST apply equally to hot globals, marked schema checks and the class and enum owners inspected during value migration. It is not a persistent package identity or proof of repository origin.

#### Scenario: Independent packages trade writer-assigned folders

- **WHEN** two independent entry imports change order or local aliases and their unchanged trees trade archive folders
- **THEN** each same-named retained global, class and enum follows its own package binding and relative file, without reinitialization or transfer to its former neighbor

#### Scenario: A genuine local file occupies a former package folder

- **WHEN** a newly imported local file displaces a directly bound package to another free folder
- **THEN** the new file receives its own initial value, the proven moved package retains its own state, and subsequent in-place edits with unchanged bindings still use normal hot compatibility checks

#### Scenario: Checked ownership is not sufficient

- **WHEN** a moved tree changes a file, gains two root owners, suffers an alias collision or depends on a relocated indirect importer whose apparent path did not change
- **THEN** affected hot state without a proven match MUST cause `E_HOT_SCHEMA_INCOMPATIBLE` before candidate initialization; the previous generation, hot values and reload count stay intact
- **AND** a subsequent compatible swap can commit without restarting the VM
