## Context
The old native alias generated source rather than using the direct native pipeline.

## Decisions
Share strict native compilation and retention metadata. Use 16-byte unboxed vectors, with lane order defined by a little-endian buffer. Reject unsupported ABI slots before code generation. Keep table shape, range checks and scalar tails in Wang.

## Risks
Callers consuming translation units cannot use a native executable as a substitute. Keep prior revision 8cd2191 available independently until host integration is replaced.
