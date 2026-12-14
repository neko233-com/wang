## Context
Editor .text has 67,845 physical records, 67,844 real fixups.
## Goals / Non-Goals
No arbitrary u16 ceiling. PE image size, address ranges and bigobj section numbering are separate boundaries.
## Decisions
Read the sentinel only for the overflow flag. Bound the input slice before reserving space. Share decoding of real records between both paths.
## Risks / Trade-offs
The real count is still bounded by COFF and memory. Test thresholds, malformed markers and real native packaging.
