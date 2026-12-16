# W167: Float64 Pow subnormal boundary on Win64

The ordinary native Pow path no longer turns an overflowing intermediate into zero before trying the existing scaled calculation for a negative integral exponent. The targeted authored fixture checked a representable positive subnormal, a signed negative subnormal, genuine signed underflow to zero, positive overflow and finite results. This is a scoped class and sign correction, not an all-input last-bit parity claim.

Foshan rebuilt only the normal Types component. Queue code and normalized relocations, other native runtime components and the unresolved import set were unchanged. The VM test and exact Win64 link-only case passed in parallel. The newly linked standalone program ran once in a separate source-free Job: 106-byte expected stdout, exit 0, empty stderr, complete EOF and no remaining process. The PE and COFF totaled 18,732 bytes; the owned copy and empty scratch dirs were removed while the canonical evidence was preserved.

No hosted CI, full regression or formal platform sign-off was used.