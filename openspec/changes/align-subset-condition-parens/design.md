## Context

The syntax in the parser's own source already uses parentheses. It is the
*text passed to the parser* that took an unrestricted expression in the
two statement branches. The checked subset front and the historical
interpreter both consume these nodes.

## Decision

Consume the outer delimiters separately, with the existing expression
parser between them. The statement must still consume a block next.
An `else if` goes through the same branch recursively. This replaces the
outer grouped-expression call frame instead of adding another recursive
group. Reuse the parser's delimiter errors, not Rust diagnostic codes.

The test VM loads only the lexer and parser. It calls `parse_program` on
text and inspects nodes or an error. It never evaluates, emits or runs the
submitted snippets. The production editor and formatter controls use the
Rust parser independently, not an editor plugin.

## Compatibility

Bare headers no longer parse in this optional component. Parenthesize the
whole test; do not change `for`. A rollback would only restore the subset
discrepancy, not change the production grammar or bootstrap policy.
