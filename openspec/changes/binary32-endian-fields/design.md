## Exact numeric boundary

Read an unsigned four-byte field with the selected Wang `binary` window, narrow the already checked bits to uint32, and reinterpret with `Math.Float32FromBits`. Write by widening the exact uint32 result of `Math.Float32ToBits` to int64 for the existing four-byte unsigned writer. A high bit is data, not a negative integer. No numerical promotion through float64, new allocation, or host code is needed.

The existing window validation runs before mutation. Finite and subnormal values, infinities and signed zero retain their binary32 bits. Numeric NaN is canonical; use integer windows for exact NaN payloads. The optional package still requires Math; the raw package does not.
