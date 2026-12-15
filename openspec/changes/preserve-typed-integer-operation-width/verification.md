# Focused verification plan

Source only until the Windows gate runs. Rejections are checked as source,
not executed programs.

1. `cargo test --locked --offline -j 2 -p wang-core --test checked_integer_operation_width`.
   Inspect the instruction's integer width separately from the checked
   destination. Cover five operators, signed and unsigned widths, mixed
   widths, preserved literals, narrowing and cross-family refusals.
2. Copy `tests/checked-integer-operation-width.test.wang` to an isolated
   `main.wang`. With one candidate CLI compare `wang run main.wang`,
   `wang run program.wanglib` from a fresh archive-only directory after
   `wang build-lib main.wang -o program.wanglib`, and the real AMD64
   executable built by `wang build main.wang --no-plugins -o native`.
   Expect exit zero and stdout `-128\n32767\n0\n-127\n128\n` each time.
   The fixture also checks the staged result, signed minimum division,
   negative remainder, argument widening, contextual and high-word literals.
3. `openspec validate preserve-typed-integer-operation-width --strict` and
   `openspec validate foundation --type spec --strict`.

These checks would not establish general arithmetic, standalone unary,
all shift, floating-point or other platform coverage.
