## ADDED Requirements

### Requirement: Source watch uses the lock observed during validation

A source-watch session MUST baseline each consumed `wang.lock` against the exact bytes validated during that attempt, or the actual not-found observation, before retrying. A prior poll or later disk read MUST NOT replace this evidence. Lock validation failure or a package never reached MUST NOT be treated as a validated absence. Manifest sampling and the authorization boundary of loader failures remain unchanged.

#### Scenario: First build or newly imported package changes its lock before publication
- **WHEN** a root or newly reached dependency lock changes, appears or disappears between a checked build and recording its baseline
- **THEN** the next poll notices the edit, even for an equal-length same-mtime replacement
- **AND** a retry validates the current lock and either rejects it or agrees with a cold build

#### Scenario: Previously observed content is restored before recording a baseline
- **WHEN** the pre-attempt poll sees A, validation consumes B and the lock returns to A before the baseline is captured
- **THEN** the next poll compares A against B and triggers another attempt

#### Scenario: Type checking fails after the loader has validated a dependency
- **WHEN** the loader succeeded but checking failed, and a consumed lock changed before the failed attempt was recorded
- **THEN** the failed baseline retains the loader observation without promoting a checked generation, while an unchanged rejected input does not spin

#### Scenario: A Windows cached package has more than one path spelling
- **WHEN** the package cache spelling differs from the canonical root used for lock validation
- **THEN** the source watch registers the same canonical lock path that was validated, without another dependency resolution
