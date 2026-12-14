# NEKO233 Win64: checked scalar matches in the register VM

Baseline `e028ccb3d2d1f26523453f0c3330c6cc037c5d62`. A separately built baseline CLI had SHA-256 `20C811C50CC62E1C9EE7A4B6668A1DD75F8F56470E119A04EF61DA4A3358DB14`. The identical successful fixture produced `18\n` in the baseline source VM and a fresh default Win64 PE; the baseline register lowerer had no match admission. This is an execution coverage change, not a claim that ordinary matching was incorrect.

| Windows-only check | Evidence |
|---|---|
| `cargo test --locked --offline -j 2 -p wang-core --test register_match -p wang-cli --test scalar_register_vm scalar_match` | Five tests passed. The source VM and rechecked archive each observed 16 actual register invocations. A freshly linked `bin-aot` PE with native runtime receipt matches their exact `18\n` stdout and zero status. The fixture checks subject/guard/result marks, skipped unrelated guards and trap-bearing unselected results, guarded repeats, bool subject/results, high-bit and maximum uint64 patterns, a counted range body and a while condition. |
| Selected guard or result fails | Source VM, rechecked archive and newly built PE all fail with division by zero. The chosen guard prints exactly `1\n2\n`; the chosen result prints exactly `1\n3\n`. Host checks the exact division span, one register invocation, three calls, empty unwound stack and a subsequent valid call on the same VM. No later arm, later outer output or structured retry executes. |
| Unsupported forms retain their path | An exhaustive Boolean match without final wildcard, text match, sequence match and a correctly typed but unlowerable builtin result all still run and print `2\n4\n5\n42\n` with zero register invocations. |
| `cargo test --locked --offline -j 2 -p wang-core --lib ir::register::tests` | Six verifier tests passed. The program generated from a real three-arm match verifies; replacing only the write from any one of those arms fails the same verifier, including the final wildcard write. |
| Wang fixture formatter, capability/doc consistency, strict change and active foundation spec, staged diff | Passed. |

The runtime executes existing private scalar instructions. There are no new opcodes, VM/native runtime changes, public bytecode/ABI, task/watch/annotation coverage claims, full stable or cross-platform runs.
