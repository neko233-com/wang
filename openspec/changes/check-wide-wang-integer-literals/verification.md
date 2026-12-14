# Windows x64 verification

NEKO233, detached base `4b341e1bccac205846e00034a3321882f3e52a8a`, direct MSVC Rust and three offline jobs. Existing runtime object generation was used to build the physical PE; no generated object or production runtime changed.

- Exact old `wang check --json` rejected both typed uint64 maximum spellings and the documented signed minimum with the lexer message `integer literal is too large`; it also rejected untyped wide, signed wide, beyond uint64 and too-negative cases while accepting ordinary int64 maximum.
- `cargo test --locked --offline -j 3 -p wang-core --test checked_wide_integer_literals -p wang-cli --test checked_wide_integer_literals`: 2 core cases and 1 Windows CLI case passed. Core verifies the uint64 Checked Compute constant holds all 64 bits, inferred positive/negative signed boundary types, and nine rejected inputs with exact UTF-8 magnitude spans and `E_INT_LITERAL_RANGE`.
- The actual default self-linked `bin-aot` PE and VM both printed exactly `18446744073709551615`, `9223372036854775808`, and two `-9223372036854775808` lines. The fixture also checks decimal, hexadecimal, binary, contexts in calls/returns/arrays/globals/assignments/comparisons/typed patterns, a high unsigned range, and ordinary unsigned/signed wrap and division behavior. The formatter checked the same source without rewriting the numeric tokens.
- Targeted `openspec validate check-wide-wang-integer-literals --strict` and `openspec validate language-core --strict` passed. No broad rerun or Linux/macOS/Wasm claim.
