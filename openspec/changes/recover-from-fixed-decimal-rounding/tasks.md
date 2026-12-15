## Source

- [x] Add recoverable fixed decimal rounding through an explicit checked result.
- [x] Share direct fixed-scale digit rounding with the legacy entry and preserve general division.
- [x] Add a healthy test for all eight modes, the independent exact values and recoverable errors.

## Evidence

- [ ] Compare the focused source fixture, source-free ABI 2 cold execution and a real default Windows native image.
- [ ] Validate the dedicated change and record the proof. Do not close arbitrary numeric or trap behavior.
