## ADDED Requirements

### Requirement: Match checked archive packages across synthetic folder moves

During a preserving VM swap, a synthetic path MUST NOT suffice to match moved package state. Require a unique one-to-one checked entry binding, identical relative entry and file paths, identical internal file edges and identical source bytes in both checked trees. Apply one correspondence to hot globals, marked schemas and migrated class and enum owners. This does not establish repository provenance or a persistent package ID.

#### Scenario: Independent packages trade writer-assigned folders

- **WHEN** two independent entry imports change order or local aliases and their unchanged trees trade archive folders
- **THEN** each same-named retained global, class and enum follows its original package import key and relative file, not the local alias, module number or prior occupant of the path

#### Scenario: A genuine local file occupies a former package folder

- **WHEN** a newly imported local file displaces a directly bound package to another free folder
- **THEN** the new file receives its own initial value, the proven moved package retains its own state, and subsequent in-place edits with unchanged bindings still use normal hot compatibility checks

#### Scenario: Checked ownership is not sufficient

- **WHEN** a moved tree changes a file, gains two root owners, suffers an alias collision or depends on a relocated indirect importer whose apparent path did not change
- **THEN** affected hot state without a proven match MUST cause `E_HOT_SCHEMA_INCOMPATIBLE` before candidate initialization; the previous generation, hot values and reload count stay intact
- **AND** a subsequent compatible swap can commit without restarting the VM
