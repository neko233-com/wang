## Design

The checked builtin calls admit the ordinary float64/uint64 signature and evaluate one argument. VM and Cranelift share the binary64 sign mask, infinity threshold, and canonical positive quiet NaN. Integer masking and unsigned comparison classify raw NaNs without evaluating them as floating point. Numeric casts, raw bytes, and binary32 remain unchanged.
