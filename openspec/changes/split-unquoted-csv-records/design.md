## Scope and ownership

The existing constructor options are checked first for both paths. If the text contains a quote, or its visible signed scalar length cannot leave room for the additional trailing split item, use the original streaming state machine. The unquoted path uses only existing length-aware Wang string splitting, matching, and string/List operations. A NUL cannot hide a later quote. Returned rows hold independent immutable field strings; no buffer borrow or Bytes permission is needed. The streaming Reader layout and all state transitions remain unchanged.

## Exact plain-record equivalence

Split on LF, then consider each segment bounded by its next CR, if any. A CR closes a record. When a CR has an empty tail adjoining LF or EOF, the empty tail does not create another row. Otherwise an LF closes the final fragment; EOF commits only a nonempty fragment. Strip exactly one BOM at stream start, including a BOM-only EOF which creates no row. All remaining empty fields and explicit blank rows are retained. Delimiters are the same validated single scalar; no split on raw Unicode continuation bytes is involved.

Check the record limit before handling a new logical row. For each field, consume its scalar count and then, when present, the delimiter's single scalar. The record-width limit is checked before admitting that delimiter as a new column, so a later column failure never hides an earlier length failure. Count and diagnostic arithmetic stays within the prechecked signed split extents or uses int64. On any refusal the private batch is not returned.

## Nonclaims

This eliminates a whole-input per-scalar array for the selected route. It still allocates ordinary line/field strings and result collections and can split a line before discovering its limit violation. This is neither zero-copy nor a bound on peak process memory, general streaming, or measured throughput.
