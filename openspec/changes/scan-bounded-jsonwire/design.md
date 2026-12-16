## Narrow wire contract

Validate one [RFC 8259](https://datatracker.ietf.org/doc/html/rfc8259) JSON value by scanning strict UTF-8 bytes and using an explicit grammar stack capped at 256 containers. Reject BOMs and unpaired escaped UTF-16 surrogates. No concurrent input mutation is assumed; returned bytes are a separate owned copy.

Punctuation and primitives are emitted in source order with inclusive start and exclusive end offsets, both relative to the captured window. Object member names are classified as key tokens and repeated spellings are not collapsed. This is not a duplicate-key policy, canonical serializer, string decoder, or object model.

Check input and token budgets independently. Work is linear in admitted bytes with fixed-depth metadata; syntax failure publishes neither the staged token list nor the captured source. Int64 admission separately validates at most 20 bytes and accumulates in the negative range so the signed minimum never enters a float or overflows.
