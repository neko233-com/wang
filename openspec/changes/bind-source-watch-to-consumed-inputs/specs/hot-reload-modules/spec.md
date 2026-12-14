## ADDED Requirements

### Requirement: Source watch retains consumed source and local dependency evidence

A source-watch session MUST compare the next poll against the source bytes recorded for that attempt and the exact successfully loaded path dependency manifests. An earlier poll or a post-check disk sample MUST NOT override those observations. These fingerprints SHALL NOT authorize an import or grant a checked cache hit.

#### Scenario: A failed check or parse sees an intervening edit
- **WHEN** a poll observes B in a known source, a failed attempt records C, and B is restored before the failed snapshot is recorded
- **THEN** the baseline SHALL retain C, unchanged C SHALL NOT spin, and B SHALL trigger ordinary validation and a result matching a cold build

#### Scenario: A newly reached dependency changes its entry
- **WHEN** a path dependency's parsed manifest changes after loading and before either a checked build snapshot or checker rejection is recorded
- **THEN** the next poll SHALL detect the change even for equal size and timestamp, without replacing the previous checked generation on rejection

#### Scenario: Configuration spelling changes on a checked hit
- **WHEN** only a path dependency manifest comment changes and the loader confirms identical checked inputs
- **THEN** an exact checker hit SHALL keep the newly consumed TOML fingerprint, not the previous hit's or the poll's bytes

#### Scenario: The loader does not finish validating a newly reached path package
- **WHEN** loading that package fails before checking
- **THEN** this change SHALL NOT add its external sources or manifest to the failed attempt's retry set
