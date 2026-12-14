## ADDED Requirements

### Requirement: Allocation-free checked float32x4 values

`@NoAlloc` MUST permit a checked by-value `float32x4` local, argument or return when the function and direct callees only use proven value operations. Admission does not extend to SIMD memory operations, buffers or other effect contracts. This constrains Wang-language heap allocation, not interpreter bookkeeping or operating-system resources.

#### Scenario: Vector-only position integration
- **WHEN** an ordinary checked function and its direct helper construct, multiply, add and extract a fixed lane from by-value float32x4 registers
- **THEN** NoAlloc checking accepts it without widening the other effect gates, and the representative Windows standalone workload has zero Wang arena allocation events.

#### Scenario: A SIMD memory operation in a direct helper
- **WHEN** an annotated caller reaches a helper that reads or writes a SIMD byte buffer
- **THEN** checking rejects the annotated call graph before execution.
