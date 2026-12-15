## 1. Source

- [x] Require both outer delimiters and the existing following block for all three condition forms.
- [x] Document migration and add parse-only AST, rejection and production tooling controls.

## 2. Verification

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test subset_conditions -- --test-threads=1`. Do not evaluate the snippets.
- [ ] Run `openspec validate align-subset-condition-parens --strict` and `openspec validate selfhost-subset --type spec --strict`.
