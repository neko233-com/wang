## Context
The interpreter is authoritative. Large text is a routine input for agent edits.
## Goals / Non-Goals
Correct exact sizing on growth, deletion, no-match and multi-byte strings. Empty-needle semantics are outside this change.
## Decisions
Measure matching spans with the existing byte search; guard length arithmetic and write directly into an owned string. Avoid a second scratch allocation. Preserve borrowed operands.
## Risks / Trade-offs
Two passes for matching strings. Recompile embedded runtime-types and verify both native suites and Editor UI fixtures.
