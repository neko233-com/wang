## Exact supported form

The complete return expression is the unshadowed builtin `Result.Ok` with a single direct `Result.Try(input)` operand. Ordinary constructor language and namespace aliasing are unchanged. The same validation proves matching Err codecs and one operand. For a direct Ok return, the enclosing Ok codec must match or admit the standard lossless same-signedness scalar widening. Other call placements, transformations around Try, narrowing and signedness changes remain explicit errors.

## Execute the existing edge

The checked statement selects a local binding or an Ok return as the success destination. Both modes use the same failure return path; direct return has no continuation on either outcome. VM keeps the original typed scalar and constructs the enclosing inline Result. Native sign-extends the decoded source only if required by its checked type, masks the returned payload to the destination codec, applies its tag and calls ordinary local cleanup on each return. Visiting the one input preserves existing argument order and dependency retention. Read-only flow shows two terminal successors for the direct return. No additional boxing, wrapping invocation, exception state or task cleanup contract.
