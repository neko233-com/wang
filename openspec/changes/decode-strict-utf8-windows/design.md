## Context

The packet example already splits the UTF-8 of U+1F375. The CSV grammar preserves control sequences across text blocks, not byte fragments. Neither consumer should guess whether a final code point is incomplete or invalid.

## Decisions

- Admit only new bytes against the caller's limit, before validation. Restrict the next logical position by subtraction before addition. Empty input is a no-op while open.
- Use a provisional existing Validator on the owned suffix and input window. It starts from zero; add the logical start of that suffix to its first bad sequence offset. A malformed call never emits a valid prefix or permits retries. Nonterminal admission failures leave all decoder state unchanged.
- A successful validator has either a complete prefix or a final unfinished scalar. Its start gives the complete byte length without another scan. Reject unrepresentable output before allocating text. Reconstruct at most the one split scalar separately and convert only complete UTF-8 bytes. No repeated text append per character. Keep at most three bytes in the decoder; caller storage can be reused immediately after return.
- A successful chunk can return up to three more UTF-8 bytes than it supplied. This limits input, not process memory, cumulative output or CSV records. Temporary objects, slices and returned text can allocate. Use one owner with input stable during each call.

## Verification

Exercise all byte cuts, malformed continuations, truncation, exact logical offsets, budget retry and both terminal states. Use the actual gameplay CSV fields and CRLF split across blocks, with old CSV behavior unmodified. Compare one compact Windows batch with strict .NET UTF-8 decoding in source, isolated archive and native execution.
