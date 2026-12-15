## Planned, not yet measured

1. One bounded Windows `cargo test --locked --offline -j2 -p wang-core --test checked_integer_shifts`. Checks the original typed width versus an enlarged destination, exact call and immediate identities, invalid-count and narrowing diagnostics, Math refusal, local shadowing, and unchanged nested generic closing.
2. From the same candidate's single default CLI, use separate owned finite jobs for source run, `build-lib`, `build-bin --no-plugins`, run of the resulting isolated ABI 2 archive with no loose module, and execution of the new real Win64 PE. Healthy `tests/checked-integer-shifts.test.wang` uses runtime parameters and tests once-only input evaluation. Check exact raw LF output below on all three executions and no extra app stderr.
3. Only `openspec validate check-fixed-integer-shifts --strict` and `openspec validate foundation --type spec --strict`.

```text
-128
128
-2
1
32768
-1
2147483648
1
9223372036854775808
1
-1
18446744073709551615
```

Inspect the actual AMD64 PE, raw outputs, and natural owned Job drain. Negative examples stop at checking and nothing from an old binary is executed. No prior arithmetic/Pow/SIMD suites are replayed. This is not dynamic shifts, SIMD shifts, full scalar arithmetic, @Deterministic, or a claim about other targets.
