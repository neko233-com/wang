# Verification

Local NEKO233 Windows x64, offline MSVC Rust; change verified from detached main `bb76bb41a73980e4ee34f896cd59ca17fd647c9c`. The pre-fix local toolchain ran two direct Wang probes:

- `let values = [1, 2.5]; Io.Println(values[0]); Io.Println(values[1]);`: old VM printed `1`/`2.5`, native printed `1.0`/`2.5`. Both new backends print `1.0`/`2.5`.
- `let small: int8 = 1; let values = [128, small]; Io.Println(values[0]);`: old ordinary check passed and both executors printed 128. New ordinary checking rejects the exact `128` source span.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_array_element_inference --test language` | 57 passed (3 + 54) |
| `cargo build --locked --offline -j 3 -p wang-cli` | Passed with locally generated Windows runtime |
| `wang format tests/f2-array-element-inference.test.wang --check` | 1 file, no changes |
| `wang check tests/f2-array-element-inference.test.wang` | Accepted |
| `wang test tests/f2-array-element-inference.test.wang --strict` | 3 passed, 0 skipped, 0 failed |
| `wang test tests/f2-array-element-inference.test.wang --native --strict` | 3 passed, 0 failed, 0 unsupported |
| `openspec validate finalize-inferred-numeric-array-elements --strict --no-interactive` | Passed |
| `git diff --cached --check` | Passed |

Rust tests verify the actual VM array payload variants, float32 precision at 16,777,217, UInt(255), and precise signed/unsigned rejection spans. Native tests execute the same Wang assertions. Data layout and allocation are not changed: VM arrays still use existing generic Value slots in a vector and Cranelift still uses i64-sized list slots; this is not a packed-allocation measurement or complete F2 claim.
