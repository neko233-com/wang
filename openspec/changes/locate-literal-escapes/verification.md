# Verification: escape diagnostic spans

**Scope:** PLAN §2 errors / §8 G3, frontend only. Windows x64 MSVC, Rust stable 1.100.1, offline test builds against `5a1b9051821fb95947468a16170a0a5cac972933` with this change. No new dialect or diagnostic fields.

## Reproduction

The new `escape_diagnostics` integration target against the unmodified lexer failed 3 of 4 tests. Its positive decoding control passed. The first failing examples were:

| Case | Old UTF-8 bytes | Correct UTF-8 bytes |
| --- | --- | --- |
| Multibyte invalid escape with BOM and valid text | 3..17 | 13..17 |
| Final backslash in a subrange | 12..18 | 17..18 |
| First of two errors in an interpolation | 32..42 | 40..42 |

## Focused validation

```pwsh
cargo +stable test --locked --offline -j 2 -p wang-core --test escape_diagnostics --test lex_contracts --test test_diagnostic_json --quiet
cargo +stable test --locked --offline -j 2 -p wang-core --test input_robustness --quiet -- incomplete_escapes_and_out_of_range_floats_fail_early source_ranges_do_not_look_past_the_last_byte
rustfmt +stable --edition 2021 --check crates/wang-core/tests/escape_diagnostics.rs
openspec validate locate-literal-escapes --strict
git diff --check
```

The groups passed 4 / 74 / 2 / 2 tests, respectively (82 passed, 0 failed, four unrelated robustness tests filtered). The Rust cases check the lexer, in-memory source compilation, original byte offsets, rendered text and scalar columns in JSONL. Positive cases include valid control and Unicode escapes, both literal modes and raw text. Rejection includes invalid scalars, incomplete delimiters and a range ending before the following character. Only local frontend groups ran; this is not a whole-workspace, native-code, cross-platform or production-stability sign-off.
