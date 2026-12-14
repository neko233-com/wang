## Semantics

The native routine recognizes only complete White_Space scalars at both ends. All of them fit in three bytes. Use the existing string allocation to copy the exact remaining UTF-8 slice, preserving embedded NUL. No locale or SDK call is needed, and the byte-oriented helper used by number parsers is unchanged.

## Source

[Unicode Character Database 17.0.0, PropList White_Space](https://www.unicode.org/Public/17.0.0/ucd/PropList.txt).
