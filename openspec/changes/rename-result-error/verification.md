## Environment

- Host: macOS 15.6 arm64 (Mac mini)
- Compiler: in-tree `target/debug/wang` built from this work tree
- Native target: host toolchain `aarch64-apple-darwin`, plugins off (`build-bin --no-plugins`)

## Evidence

| Check | Command | Result |
| --- | --- | --- |
| Checker acceptance and rejection | `cargo test -p wang-core --test f2_inline_result` | `6 passed; 0 failed` (new test: `builtin_result_uses_error_and_rejects_removed_err`) |
| Reference VM, built-in Result | `wang test tests/F2InlineResult.test.wang -q` | `2 passed, 0 skipped, 0 failed` |
| Native macOS, same source | `wang test tests/F2InlineResult.test.wang --native -q` | `native: 2 passed, 0 failed, 0 unsupported, 1 file(s)` |
| Migrated Result files | `wang test <each of 9 migrated *.test.wang> -q` and `--native` | all `0 failed`; `F2ResultLocalStrong.test.wang` ran via `wang run` (`result live owner cleanup passed`) and is covered by `wang-aot` unit tests |
| Native standalone sample | `wang build-bin /tmp/.../Builtin.wang --no-plugins` then run | output `-3`, `7`, `true`, exit 0 (VM output identical) |
| Old spelling diagnostics | `wang check` on `Result.Err(0)`, `return Result.Err(0)`, `match ... Result.Err(e)` | all `[E_RESULT_ERR_REMOVED] built-in Result.Err was renamed to Result.Error` |
| Missing variant text | `wang check` on `match (r) { Result.Ok(v) => v }` | `E_MATCH_MISSING ... missing: Result.Error(_)` |
| Custom enum named Result | `wang run` on `enum Result { Ok = 0, Error = 1 }` and `{ Ok = 0, Err = 1 }` | both execute as before |
| Pre-existing failures (unrelated) | `cargo test -p wang-core --lib` | `278 passed; 7 failed` (builtin package naming, global-init proof, shard packing; none touch Result) |

## Deliberate limits

- Internal arm identifier remains `InlineVariant::Err`; tag bits, layout, C ABI and error codes are unchanged.
- `Result.Try(...)` keeps its name and returns `Result.Ok` / the error arm; only the constructor/pattern spelling changed.

## Not covered here

- Windows x64 plugin-free PE and fresh ABI2 archive run.
- Linux x64 validation.