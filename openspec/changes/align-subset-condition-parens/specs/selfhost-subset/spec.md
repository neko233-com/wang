## ADDED Requirements

### Requirement: Parenthesized conditions in the optional parser

The historical Wang subset parser MUST consume one pair of parentheses enclosing the entire condition of each `if`, `else if` and `while` before the block. It MUST preserve the existing expression token order and report malformed headers through its own parser error path. This does not replace the Rust compiler or change range syntax.

#### Scenario: Nested condition and range
- **WHEN** the parser reads `if ((a) && (b)) {} else if (c) {}`, `while (n < limit) {}` and `for i in 0..1 {}`
- **THEN** the branch and loop conditions contain the same postfix operands and operators as before, and the range needs no outer parentheses

#### Scenario: Reject a bare or partially grouped condition
- **WHEN** the parser receives `if ready() {}`, `if (a) {} else if b {}` or `while (a) && b {}` as text
- **THEN** it reports a delimiter error and does not return a program for evaluation
