## MODIFIED Requirements

### Requirement: Reproducible particle replay
The standalone example MUST use integer-only seeded initial conditions and compare both weighted coordinates each frame against an independent closed form before printing one record per frame. The optional exact argument 0, 1 or 2 specifies the initial phase of the fixed 1, 2, 3 tick schedule; missing argument means 0. The fixture comparator MUST identify the first differing, missing, extra or malformed observed frame. Exact matching recorded coordinates do not assert general state identity.

#### Scenario: Same default input on two backends
- **WHEN** VM and native run examples/particle_replay.wang without program arguments
- **THEN** both return zero with identical 10000-line output, starting with 1:6672:-8769 and ending with 10000:1106562:-868683.

#### Scenario: Injected phase or first divergence
- **WHEN** VM and default Windows native run the example with identical explicit phase 2
- **THEN** both produce identical bytes across all 10000 observed frames, with a first record of 1:6782:-8855.
- **AND WHEN** an otherwise valid recording uses a different phase or differs at a later frame
- **THEN** the fixture checker identifies the first observed mismatch and displays the two record values.
