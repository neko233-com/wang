## Exact wire budget

Pass a list of rows containing UTF-8 bytes, a delimiter encoded as one allowed Unicode scalar, and per-call record, column and output-byte limits. Byte input permits constant-time length checks before copies or scans; converting arbitrary strings outside the API would not share this bound. NUL and embedded CR/LF are preserved in fields.

The first pass budgets row framing, delimiter bytes, doubled quotes and field bytes. It validates each private byte snapshot using the existing Wang UTF-8 checker. The emitter uses only successfully captured rows; inputs are not returned or mutated. For `encode_rows_into`, offset and capacity are checked first, the effective byte limit is their smaller cap, and no writes occur before validation succeeds.

Private field payload copies total at most the effective byte limit. Row/column bookkeeping is also bounded by the limits and framing overhead; owned encode may hold an additional output-sized buffer. Destination bytes outside the written interval are unchanged. The caller must not concurrently mutate row lists or destination. This is not a filesystem transaction.
