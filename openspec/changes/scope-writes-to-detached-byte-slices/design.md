## Decision

Use the checked builtin method, exact receiver and result types, and both checked int32 bounds. Grant a private binding fact after the initializer has been analyzed in order. Clear the fact on exposure, intersect it at joins, and do not re-establish it by assignment.

## Runtime bounds

Current VM Slice creates independent byte storage from a copied vector. Win64 Slice creates a new byte buffer. Neither View nor Sub participates in the checked Slice proof. Current write-window writer and runtime range checks still apply.
