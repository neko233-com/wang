# Verification

NEKO233 Windows x64, offline MSVC Rust, locally built Cranelift CLI and native runtime.

Before this change ordinary `wang check` accepted a declaration `var view: memview;`. Calling `view.Len()` from an ordinary main function failed in the VM with `void has no methods`. The new ordinary check rejects the declaration with `E_GLOBAL_INIT_REQUIRED`; no opt-in ownership flag is needed.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_definite_initialization --test value_struct --test match_patterns` | 11 passed (5 + 3 + 3) |
| `cargo build --locked --offline -j 3 -p wang-cli` | Passed |
| `wang format tests/f2-definite-initialization.test.wang --check` | 1 file, no changes |
| `wang check tests/f2-definite-initialization.test.wang` | Accepted |
| `wang check <bare memview fixture>` | Nonzero with `E_GLOBAL_INIT_REQUIRED` at the declaration |
| `wang test tests/f2-definite-initialization.test.wang --strict` | 2 passed, 0 skipped, 0 failed |
| `wang test tests/f2-definite-initialization.test.wang --native --strict` | 2 passed, 0 failed, 0 unsupported |
| `openspec validate require-initialized-global-handles --strict --no-interactive` | Passed |

Rust regressions cover eight spellable handle types without initializers, prior class/enum rules, local `let/val/var` syntax, missing/duplicate/unknown/wrong-type fields in constructor branches, and initialized view/Rc usage in the VM. Explicit Rc global native storage is not claimed. This is not general definite-initialization proof of global dependency orders, reflection, or all of F2.
