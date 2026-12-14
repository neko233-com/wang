## Decisions

The shared signed-decimal descriptor maps the builtins and string
methods to i32 or i64. VM retains its Rust trim/parse and call span.
Native dispatches using the same width and the existing scalar return
carrier; i32 uses a new runtime helper while the existing i64 signature
stays unchanged. Evaluate the original operand exactly once.

Share the Unicode White_Space byte bounds from String.Trim, without
allocating a trimmed string. Accumulate unsigned magnitudes only after
a width-specific cutoff/last-digit check, and express i64 minimum
without negating a signed minimum. Every remaining byte must be an
ASCII digit after the optional sign. Only failure formats a diagnostic;
small messages fit on the stack, and longer messages preserve the
original text. Native uses its ordinary failure/reporting entry, not
new recovery for tasks. Existing checked task closures still reject
the parser. No float grammar or scheduling change.
