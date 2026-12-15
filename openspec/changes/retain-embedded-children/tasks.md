## 1. Implementation

- [x] 1.1 Add explicit index/key retain to the embedding C exports and header; document key selection, errors and ownership.
- [x] 1.2 Cover a Wang-produced hierarchy, an independently built map, existing non-owning reads, refusal and release through live engines.

## 2. Scoped evidence

- [x] 2.1 Run `cargo test --locked --offline -j 2 -p wang-embed --test nested_handles` with default features on Windows.
- [x] 2.2 Validate `openspec validate retain-embedded-children --strict` and `openspec validate embed-value-handles --type spec --strict` offline.
