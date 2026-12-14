## Checked shape

Only `Option<uint64>` adds a full-width unsigned payload. Ordinary declared type and constructor inference use the shared option payload resolver. Other inline sums retain their current types and packed tag. Existing pattern coverage, lexical binding, type/escape checks and local linkage apply.

## Carrier

The shape selects Packed or SplitU64, before either backend interprets bits. A split VM value reuses the inline shape and word with a separate presence bit; absence has a zero word and clear flag. Win64 uses the existing four-lane internal value carrier with [low 32 payload bits, high 32 payload bits, present, zero]. The backend carrier is not a Wang vector, does not weaken type checking, and does not expose native serialization or a stable public data layout. Both sides use the full uint64 when binding Some and compare canonical values, with no sentinel.

Legacy packed Option and Result continue through the original I64 path. No heap allocation is needed to construct, pass, return or match the new value. Scope remains ordinary synchronous functions and initialized locals; no global, container, erased, async, foreign or other 64-bit sum support.
