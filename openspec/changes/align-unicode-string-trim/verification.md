# Windows verification

NEKO233, Windows x64 MSVC. Baseline aae538f printed 1 in VM and 3 in the default native PE for the trimmed scalar count of NBSP + x + ideographic space. Reproduced using the real baseline CLI and executable.

- `wang test tests/string-unicode-trim.test.wang --strict`: 2 passed.
- Fresh native runtime + offline CLI, `wang test tests/string-unicode-trim.test.wang --native --strict`: 2 passed, 0 unsupported.
- `wang test tests/replace_unicode.test.wang --native --strict`: 2 passed.
- Format passed. No platform cross tests, hosted CI, or unrelated runtime changes.
