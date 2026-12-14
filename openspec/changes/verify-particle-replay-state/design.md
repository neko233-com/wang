## Context

The existing 10,000-frame replay checks weighted positions only. The separate 130-particle benchmark verifies final state, not every intermediate update. Neither is a general replay format.

## Decisions

- Freeze the eight seed-233 rows independently. For each row, evaluate x0 + t*vx0 and y0 + t*vy0 using scalar integer arithmetic; do not read the simulation to calculate the expectation. Compare constant velocities too.
- Retain the existing closed-form tick prefix, independent of incremental stepping. Frame 1..10000, phase 0..2 imply at most 30000 ticks. With initial magnitude at most 512 and speed at most 5, the coordinate bound is 150512 and each weighted sum is bounded by 36*150512. Neither expected nor healthy actual values need int32 wraparound.
- Compare four-lane windows at rows 0 and 4 in x, y, vx, vy order. Reuse the loaded coordinates for the original moment checks. Format a diagnostic only on failure. No recovered state, new flags or persistent mutable snapshots.
- The extra checks belong to this deterministic fixture, not the production frame kernel. A compact output record by itself still cannot prove equality of arbitrary states.

## Validation

Independently step an integer reference, check all seed constants, verify the healthy default and phase-2 traces against the old bytes, and exercise the changed source, isolated archive and actual Windows x64 PE. Inject only the two described benign state edits into private temporary copies. Assert each failing output has exactly the healthy prefix and expected first diagnostic. No installed test switch.
