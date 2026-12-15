## Contract and scope

`parse_json_path` in `crates/wang-core/src/builtins.rs` uses `number.trim().parse::<usize>()` inside brackets. A final bare segment instead goes straight to integer parsing, and an earlier bare segment is a literal key. The VM remains the reference. No spec for another query language is imported.

## Implementation

In `crates/wang-aot/src/runtime_types.c`, forward-declare the private `t_trim_bounds` helper and pass it only the byte window already scanned by `t_path_next`. Its two offsets are relative to that window; the original cursor still advances past the closing bracket. Pass the remaining length and pointer to the existing `t_path_index`. No new allocation, copy, character table, terminator scan or change to range checks.

`t_path_walk` uses this tokenizer for reads and removal. `wang_json_write` uses it for depth and growth checks and again for the write. A single change keeps those passes identical. Preserve the current handling of empty or invalid bracket tokens and of the path outside brackets. Do not alter literal Put, Json.Order, numeric conversion, VM, ownership or ABI.

## Verification and rollback

See the [Windows validation plan](validation.md). Roll back the source and matching native Types object and CLI together. New builds must not link the previous object.
