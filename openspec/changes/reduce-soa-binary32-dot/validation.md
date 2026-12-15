# Focused Windows validation plan (not results)

Use one pinned ordinary Wang CLI built with the candidate version of `soa_float`. Verify that the CLI includes the exact candidate Wang package bytes, the unchanged `soa` and `binary` dependencies, and the expected runtime objects. No C rebuild is needed. Use a fresh private working directory and Wang home, no plugins, network or prior application cache. Bound each child in a private Windows Job before execution, capture stdout/stderr through EOF and record the exit and empty Job.

1. Run `wang test crates/wang-core/stdlib/tests/soa_float.test.wang --strict -j 1` and repeat with `--native`. Require the three existing tests and the new overlapping-window test, with no skips or unsupported cases. The same-column score is 2 + 6 + 12 + 20 + 30 = 70, word 0x428c0000. The test compares all backing bytes to a snapshot.
2. Copy [the fixture](../../../tests/fixtures/soa-binary32-dot.wang) verbatim as a standalone source. Use `wang run <source>`, `wang build-lib <source> -o <archive>` and `wang build <source> --no-plugins -o <bin>`. Check the AMD64 PE, packaging manifest and default ABI 2 archive with its entry and package closure. Move the private source copy out of scope. In another clean directory containing only that archive use `wang run <archive>`; launch the native executable directly in a separate clean directory.
3. Require exit 0 and identical raw stdout against the oracle below on all three routes; no diagnostics except the ordinary cold install notice. Check `wang format <file> --check` on the three changed Wang files only, `openspec validate reduce-soa-binary32-dot --strict` and `openspec validate soa --type spec --strict`. Preserve artifact hashes and the first unexpected outcome.

## Independent oracle

For B = 2^24 the next higher binary32 number is B + 2. Each B + 1 rounds to even B, then subtracting B gives +0. Left-folding the first eight terms gives 5; reducing the two blocks independently then adding would give 6. The ninth term adds 5. The product (1 + 2^-23)(1 - 2^-23) rounds to 1 before adding to -1; a fused operation would leave -2^-46. Neither backend supplies expected values.

| Lines | Independent data | Decimal words or negative error codes, in order |
| --- | --- | --- |
| 1–10 | Prefix lengths 0 through 9; sums 0, B, B, 0, B, B, 0, 3, 5, 10 | 0, 1266679808, 1266679808, 0, 1266679808, 1266679808, 0, 1077936128, 1084227584, 1092616192 |
| 11 | -2.5, unsigned high bit | 3223322624 |
| 12–14 | Separate rounding in scalar and complete block; +0 plus a negative zero product | 0, 0, 0 |
| 15–18 | Minimum subnormal doubled; maximum finite doubled; cancellation of opposite infinities; raw NaN operand | 2, 2139095040, 2143289344, 2143289344 |
| 19–25 | Empty end; negative count; both starts invalid; invalid right even when empty; largest count; short right; largest left start | 0, -1, -2, -3, -2, -3, -2 |

Encode each decimal with one LF: 25 lines, 155 bytes, SHA-256 `3D0FAADEBAC6B8328BB26DF71EBB0F252E93E1831C32252333CEC0A9510DB897`. The fixture also checks unchanged inputs including external sentinels and a NaN payload. No forged input, concurrent mutation, arbitrary floating replay or cross-platform assertion is included.
