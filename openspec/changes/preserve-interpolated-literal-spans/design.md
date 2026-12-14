## Decisions
- An ordinary interpolated string is one outer lexer token, including expression text. Raw strings and bytes also have exact ranges. The formatter uses those half-open byte intervals directly, without decoding and re-emitting the tokens or rescanning nested quotes itself.
- Exclude the script shebang from lexing and retain the existing handling of a leading UTF-8 BOM. Advance offsets against original input, not output length. Continue scanning code as soon as the token closes, including a closing brace or another opener on the same line. Block comments still nest and lines beginning in protected material stay byte-exact.
- Source with quotes incurs a linear lexer pass and transient source/token storage. Drop tokens after collecting just the ranges needed during formatting. Do not trust recovered ranges after a lexing error. The CLI still diagnoses invalid syntax before formatting; a direct editor buffer with a failed literal scan remains untouched.

## Non-goals
No new literal or interpolation syntax, expression reflow, general parser error repair, editor package release, or performance claim. The existing parser determines which examples are valid.
