# Verification

The old Windows CLI reproduced reversed source order when line 1 was in function zebra and line 2 in alpha. It reported Unicode character columns but no query-visible byte span. The first error followed the text é🌱 and its first digit began at absolute byte 50 in the reproduction.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-cli --bin wang --test f5_query_diagnostics --test foundation` | 20 passed (13 CLI unit, 2 dedicated integration, 5 existing foundation contract), 0 failed |
| `openspec validate stabilize-query-diagnostic-spans --strict --no-interactive` | Passed |
| `git diff --cached --check` | Passed |

Tests exercise multi-module displayed-path sort; positions in CRLF input with two- and four-byte UTF-8 characters; stable identical-location ties including line/column fallback; no source file or no usable range; repeated byte-identical output from the same fixture; and legacy stderr JSON Lines without new properties. Existing query tests independently preserve layout, symbols, IR, check and capabilities behavior.

No compiler/backend changes, cache implementation, cross-platform gate or F5 signoff.
