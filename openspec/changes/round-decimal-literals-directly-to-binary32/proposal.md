## Why

A decimal source literal can round to a binary64 value that is exactly
halfway between adjacent binary32 values. Demoting that value loses
which side of the binary32 midpoint the original token was on.

## What Changes

Preserve both independently rounded values in the internal decimal literal
payload. The source VM and Win64 compiler choose the checked literal width.
Keep explicit casts of previously typed values, binary64 annotations, source
grammar, and archive formats unchanged.
