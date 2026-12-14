## Design

Use one escape decoder for ordinary and byte strings. Before consuming the backslash, remember its slice-relative position; convert the consumed interval once with the lexer's normal absolute-span helper. A missing brace does not consume a closing quote, the following identifier, or a scalar beyond the input. An unmatched final backslash is reported once and terminates the enclosing literal. Raw strings and interpolation scanning stay separate.

Successful Unicode escapes decode directly from the bounded hex slice. Neither a diagnostic nor successful decoding needs a copy of all the preceding text or an owned copy of the hex digits.
