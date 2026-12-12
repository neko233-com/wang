## ADDED Requirements

### Requirement: Bounded recursive test discovery

Both test runners MUST discover regular test files without following symbolic links or Windows reparse points encountered while walking a directory. An explicit single file remains an explicit request.

#### Scenario: Test fixture contains a parent loop

- **WHEN** an earlier filesystem test left a link to a parent and a link to a sibling test
- **THEN** recursive discovery terminates and returns the original files exactly once
