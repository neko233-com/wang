## ADDED Requirements

### Requirement: Checked float32x4 comparison and whole-lane selection

Simd.LessFloat32 SHALL return int32x4 masks with -1 for true and 0 for false, using ordered binary32 comparisons and the scalar NaN error. Simd.SelectFloat32 SHALL use a zero mask lane to choose the false input and any nonzero lane to choose the true input. Each operand SHALL execute once in source order. These operations SHALL use the existing Simd policy and ordinary typed call scope, with no new ABI.

#### Scenario: Move and clamp four boxes

- **WHEN** a program compares four independently moved coordinates to their lower and upper bounds and selects lane-wise
- **THEN** source, reopened archive and native execution produce the same lanes, preserve chosen signed zero and use whole-lane selection for either negative or positive nonzero masks.

#### Scenario: An ordered comparison cannot compare NaN

- **WHEN** any lane of either checked comparison operand is NaN
- **THEN** the normal execution path reports the existing numeric error after the operands, without publishing a mask or performing later program effects.

#### Scenario: Closed typed and module boundary

- **WHEN** inputs have the wrong vector types, the Simd module is disabled, or source uses the pair in an unproved effect or scoped task contract
- **THEN** existing checking refuses it without changing the semantics of ordinary by-value addition, multiplication, lane extraction or byte access.
