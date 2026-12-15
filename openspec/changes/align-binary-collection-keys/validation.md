# Focused Windows validation plan (not results)

Use one clean integrated default compiler and the unmodified Windows runtime bundle. Verify the measured source, CLI, dependency and embedded runtime identities before reusing it. This change does not require a new COFF build. Do not execute an old binary. Each invocation gets a bounded private Job before execution, both output streams, an exit record and a check that all members exited.

Use the [fixture](../../../tests/fixtures/binary-collection-keys.wang) in a fresh private source directory. Use separate empty working directories and Wang homes for the consumers; no plugins, external inputs or prior application cache.

1. Run `wang run <source>`, `wang build-lib <source> -o <archive>` and `wang build <source> --no-plugins -o <bin>`. Verify a one-module ABI 2 archive and an AMD64 executable, and record the packaging manifest.
2. Move the private source copy out of scope. Put only the archive in its isolated directory and use `wang run <archive>`; launch the resulting native executable directly from another directory. All three executions must exit 0, with no diagnostics except the ordinary cold install notice.
3. Run only `wang format <source> --check` on the unchanged fixture, `openspec validate align-binary-collection-keys --strict` and `openspec validate language-core --type spec --strict`. Record hashes and process receipts. Stop at the first mismatch.

## Independent oracle

Use the same expected numbers for a copied buffer and for matching nonzero-offset windows with different surrounding data. Do not infer expected values from either language backend. A = 00 FF 41, B = 00 FF 42. The shorter 00 FF and both empty ranges are distinct from A. Two empty ranges match each other.

| Observation, in output order | Expected decimal lines per case |
| --- | --- |
| Entry count and values after setting A=7, B=13, then equal A=11 | 2, 11, 13 |
| Saved key suffixes before changing A | 65, 66 |
| New map suffixes after removing A and reinserting its copy with value 17 | 66, 65 |
| New set suffixes after the corresponding remove/add | 66, 65 |
| Old set size after changing only the removed A to match B; live copy's value | 2, 17 |

Concatenate these eleven decimal lines twice, each terminated by one LF. Assertions inside the fixture also check duplicate refusal, typed read-only queries, misses, empty windows and retained shallow aliases. No malformed program, concurrency, full deterministic replay or other platform is part of this group.
