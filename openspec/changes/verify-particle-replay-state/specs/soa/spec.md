## ADDED Requirements

### Requirement: Complete fixed particle state before emission

For each of the 10,000 frames of the seed 233 replay, the example MUST check all 32 signed integer cells against fixed per-row initial data and scalar elapsed-time equations before checking and emitting the existing moments. The first mismatch MUST fail with frame, field (x, y, vx, vy in this order), zero-based row (ascending within a field), expected and actual values. The program arguments, normal output and library API MUST NOT change.

#### Scenario: Weighted moments alone would miss two changes
- **WHEN** a private phase-2 fixture adds 2 to x at row 0 and subtracts 1 at row 1 after the frame 5000 update
- **THEN** both weighted moments are unchanged, but checking stops before printing that frame with x row 0 expected 9639, actual 9641

#### Scenario: No next update to expose a velocity change
- **WHEN** a private phase-2 fixture changes vy at row 7 from 1 to 2 after the last update
- **THEN** frame 10000 reports vy row 7 expected 1, actual 2 and the healthy prefix ends at frame 9999

#### Scenario: Healthy default and phase-2 recordings
- **WHEN** no state changes outside the specified updates
- **THEN** each execution retains all 10000 original records byte for byte without extra output
