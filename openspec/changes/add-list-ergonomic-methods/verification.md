## Environment

- Host: Windows x64 (FOSHAN)
- Compiler: in-tree `target/release/wang.exe` built from this work tree
- Native target: `--target native` (MSVC x64), AOT types object refreshed from the current sources

## Evidence

| Check | Command | Result |
| --- | --- | --- |
| Reference VM, whole surface | `wang test tests/ListErgonomics.test.wang` | `result: 1 passed, 0 skipped, 0 failed` (12 sub-checks inside one test function) |
| Native win64, same source | `wang build tests/ListErgonomics.test.wang --target native -o %TEMP%\list_aot_v` then run the PE | `1 module(s)`, PE exit code `0`, identical answers |
| Class-element refusal on native | `probe` with `List<Item>` + `IndexOf` | rejected at build: ``AOT `List.IndexOf` needs element equality for `Item`; this backend compares class instances by identity`` |
| Sequence equality regression | `cargo test -p wang-core --release --test scalar_sequence_equality` | `2 passed; 0 failed` |
| Argument/slot regression | `wang test tests/CallArguments.test.wang` | `1 passed` |
| Array parity regression | `wang test tests/ArrayParity.test.wang` | `2 passed` |

## Deliberate limits

- `CountOf` is the by-value counter because `Count` is already the LINQ predicate form; no overload was added to `Count` or `First`.
- Class-element `IndexOf` / `CountOf` / `RemoveValue` are a native compile-time error, not a silent identity comparison. The VM answers by field value; the two backends are not allowed to disagree, so the native side refuses rather than guessing.
- `Fill` writes in place and never grows; growing a list stays `Push` / `AddRange` / `Insert`.

## Not covered here

- `Map`, `Set`, `Queue`, `Deque` ergonomics are out of scope for this change.
- `Sort`, `Slice`, and any predicate-taking mutator are out of scope.