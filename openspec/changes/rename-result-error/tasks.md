## 1. Surface

- [x] Map built-in `Result.Error` to the existing error arm and display `Result.Error(_)` in missing-variant lists.

## 2. Explicit rejection

- [x] Reject the removed built-in `Result.Err` spelling with `E_RESULT_ERR_REMOVED` in constructor, bare value and match-pattern positions.
- [x] Keep user declarations named `Result` (enum/struct/interface/alias/local/global) resolving normally, including custom `Error` and `Err` variants.

## 3. Migration

- [x] Migrate bundled Wang standard library, tests, fixtures and Rust-embedded Wang snippets from `Result.Err` to `Result.Error`.
- [x] Update `docs/language-reference.md`, `docs/soa.md`, `docs/embedding.md` and `openspec/specs/embed-value-handles/spec.md`.

## 4. Verification

- [x] `cargo test -p wang-core --test f2_inline_result` covers `Result.Error` acceptance, old-spelling rejection, missing-variant text and custom named enums.
- [x] `wang test tests/F2InlineResult.test.wang` and the migrated Result test files pass on the reference VM and on native macOS arm64 (`--native`).
- [ ] Same sample on a fresh ABI2 archive and a plugin-free Windows x64 PE.
- [ ] Linux x64 Kiri/Kiri-compatible validation once the Windows gate closes.

## 5. Documentation

- [x] Language reference §7.9 records the rename, `E_RESULT_ERR_REMOVED` and the unchanged layout/ABI boundary.