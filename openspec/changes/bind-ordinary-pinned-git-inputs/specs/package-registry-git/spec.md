## ADDED Requirements

### Requirement: Ordinary pinned Git builds consume the selected tree

An ordinary checked load with a selected Git pin SHALL validate each consumed file, manifest and declaring lock against a regular blob in that pin. It SHALL use pinned UTF-8 text, not transformed working bytes. An optional lock SHALL be absent from both the worktree and tree to be absent as a checked input.

#### Scenario: A cached input differs without a commit change
- **WHEN** the cached tree has the correct selected HEAD but a consumed file or config differs, or no regular blob backs a consumed file
- **THEN** the build refuses before publishing an archive
- **AND** it does not modify the cached input or output archive

#### Scenario: The Windows checkout contains the complete CRLF rendering
- **WHEN** all newline bytes of a CR-free pinned text blob are rendered as CRLF in its Windows checkout
- **THEN** checking and packing use the canonical Git blob
- **AND** watch retains the actual validated checkout bytes in its polling baseline
- **AND** a mixed or otherwise changed rendering is refused
