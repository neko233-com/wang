## Decision

AOT owns native target aliases and the existing actual compiler override precedence. The query consumes this logic but does not launch a compiler or SDK. Raw target parsing does not certify targets.

## Boundaries

The default local PE path is limited to Windows x64 MSVC. This change does not add cross-platform or console execution coverage.