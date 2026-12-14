## 1. Contract

- [x] Match the 29 reserved spellings (28 tokens) in the lexer, language-core R3 and language reference §15.1. Pin each reserved word's binding error and span, contextual names and ten unknown short numeric types.
- [x] Describe existing async/await, ordinary go, and contextual func behavior without changing the grammar.

## 2. Verification on NEKO233 (Windows x64)

- [x] cargo test --locked --offline -p wang-core --test lex_contracts: 74 passed.
- [x] cargo test --locked --offline -p wang-cli --test keyword_contract: 2 passed. Source VM and newly linked default standalone Win64 PE both exited 0 and printed four lines: 42, 43, 44, 15. This covers typed await, ordinary go, all documented contextual wang/func forms, val and ordinary contextual/short identifier bindings.
- [x] Source VM run and native build rejected the six fixtures with identical diagnostics: reserved async/await bindings, unqualified go statement syntax, synchronous await, and the unbound type names i32/f64. No native package manifest was published for an invalid fixture.
- [x] Scoped Rust formatting, git diff --check, and strict OpenSpec validation for this change, language-core and async-await.
- [x] No change to production compiler/runtime, runtime assets, editor submodule pins or PLAN. No cross-target or whole-workspace gate claimed.
