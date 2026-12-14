## 1. Implementation
- [x] 1.1 Confirm the W29 output change using an isolated legal CLI input with a real CRLF.
- [x] 1.2 Use checked lexical boundaries for literals, preserving code and nested block comment scanning outside them.
- [x] 1.3 Add the LF/CRLF, delimiter, script, byte literal, malformed buffer and execution matrix.

## 2. Integrated Windows validation
- [x] 2.1 Run the focused `format_matrix` target including second-pass and VM output checks.
- [x] 2.2 Run the production CLI on the isolated input before and after two format passes. Verify check-only status, exact file and output bytes, and refusal of invalid syntax.
