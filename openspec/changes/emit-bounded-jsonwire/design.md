## Output budgets and ownership

Before quoting, check byte geometry and the minimum output size, then validate a private UTF-8 snapshot. Measure escape expansion before allocating or touching a destination. Use short escapes for quote, backslash and common controls; encode other C0 controls with lowercase hexadecimal. Preserve raw Unicode, slash and all other legal bytes.

The caller-window quoting API permits overlapping source and destination because emission reads only the captured bytes. Failure changes no caller bytes, and success changes only the emitted interval. The caller must not concurrently mutate its destination. Temporary source bytes and the output allocation have separate caps.

Compaction validates exactly one value via the existing scanner, counts original nonoverlapping token widths, and copies only the original tokens. It removes framing whitespace outside tokens, not whitespace contained in strings. It does not canonicalize numbers, escapes, object member order or duplicates.
