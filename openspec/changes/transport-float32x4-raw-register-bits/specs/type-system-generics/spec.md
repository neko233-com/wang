## ADDED Requirements

### Requirement: Checked raw binary32 vector register transport

Simd.Float32x4ToRawBits and Simd.Float32x4FromRawBits MUST evaluate one concrete float32x4 or int32x4 operand respectively, once, and return the other vector type by value. Lane i preserves all 32 bits. No conversion, rounding, NaN normalization or lane permutation is allowed. The explicit calls do not extend casts or effect authority.

#### Scenario: Independent integer words become binary32 lanes
- **WHEN** an ordinary checked program passes four signed integer lane words including negative zero and a noncanonical NaN word
- **THEN** storing the resulting float32x4 through the existing raw vector window produces exactly those words in lane order

#### Scenario: Independently loaded binary32 words become integers
- **WHEN** an ordinary checked program loads four raw binary32 words and then uses Float32x4ToRawBits
- **THEN** each returned int32x4 lane holds the original word, with the usual signed lane interpretation available to integer comparisons and masks

#### Scenario: Native transport is packed and by value
- **WHEN** the default Win64 backend lowers either exact checked call
- **THEN** it reinterprets the same packed 128-bit register, without a floating operation, scalar lane transport, memory buffer, allocation or boxing

#### Scenario: Raw transport does not widen the general language
- **WHEN** source attempts the operations with an incompatible or erased type, denied Simd module, or unproved effect or async context
- **THEN** the program remains statically refused, and ordinary as casts still do not reinterpret the vector types
