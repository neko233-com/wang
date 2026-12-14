## Decision

Identify a Boolean source and a fixed-width integer result during checked Compute lowering. Both backends consume this checked cast kind, share the canonical scalar bits and retain the existing typed result-width handling. VM requires an actual Boolean rather than reading a general numeric conversion with a zero fallback. Native accepts the existing scalar Boolean register forms, normalizes to a Boolean condition, and emits the same bits. Retain the public IR opcode spelling and keep unrelated casts unchanged.

No optimizer, runtime C, FFI, scheduler or policy changes are required.
