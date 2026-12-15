## ADDED Requirements

### Requirement: Wide signed Int32 SIMD sum

Simd.SumWideInt32 MUST evaluate exactly one concrete int32x4 operand once and return the exact signed int64 sum obtained by sign-extending each lane before adding. The checked VM and the ordinary default Win64 AOT path MUST agree, preserving existing Simd authority and effect admission.

#### Scenario: Signed tile deltas exceed one word

- **WHEN** four signed lanes contain any mixture of extrema, negative values and nonnegative values
- **THEN** the result is their mathematical sum in [-8589934592,8589934588], with no 32-bit wrap, saturation or unsigned interpretation

#### Scenario: Unproved operands stay unadmitted

- **WHEN** an operand does not have the exact checked int32x4 type, the arity is not one, or the call is not ordinary synchronous
- **THEN** no wide-sum operation is admitted
