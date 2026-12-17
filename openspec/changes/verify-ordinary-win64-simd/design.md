Use the existing resolved SimdOp descriptors. Prefix operations already
require concrete typed operands before conversion. Full-window operations
now check the concrete byte buffer before ordinary expected-type coercion
and reject unresolved offsets while retaining normal contextual literal
typing and lossless integer widening. Both runtime backends check the
actual carrier against the declared nonnegative int32 byte addressing
range. The native complete-window branch uses the original checked offset
directly, without reducing a wider carrier first. Neither path reads or
writes payload until the whole requested window has been validated.

The one ordinary Wang sample separates register math from explicit byte
buffer, SoA, and console operations. Same-source native structural tests
inspect three exact register kernels and the full memory store guard. Use
existing local toolchain and runtime objects, no runtime role or API
addition. The standard Windows x64 MSVC mode is not an ARM64 or all-host
floating environment guarantee.
