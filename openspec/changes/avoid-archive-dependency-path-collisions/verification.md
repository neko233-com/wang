# Archive namespace verification (Foshan, Windows)

## Baseline failure

Repository `51b1d951544e8064cc4ac1f55f02ee30e4b714ce`; Wave11 CLI SHA-256 `46BF964932ED1E600D278D7165F78B0AC6B2A4D8C9219A8D7E9B453456551E75`, checked before and after. Each CLI invocation ran in its own Windows Job before user code, with a 15-second deadline and bounded cleanup. No registry or network dependency.

Create fresh sibling directories `app`, `library`, and `cold`, point `WANG_HOME` at an empty location. The app and library manifests set `[package]` with names `local-app`, `local-lib` and entry `main.wang`; only the app adds `[dependencies]` with `local_alias = { path = "../library" }`.

- `app/deps/pkg0/main.wang`: `pub fn answer() -> int { return 1; }`
- `library/main.wang`: `pub fn answer() -> int { return 41; }`
- `app/main.wang`:

```wang
import local_alias as shared;
import "deps/pkg0/main.wang" as own;
fn main() { Io.Println(shared.answer() + own.answer()); }
```

1. In `app`, `wang run .` returned 0, stdout `42`.
2. In `app`, `wang build . --mode lib -o <absolute-path-to-cold>/local.wanglib` returned 0. The file list was `main.wang`, `deps/pkg0/main.wang`, `deps/pkg0/main.wang`. The package link pointed at the duplicate.
3. In `cold`, `wang run local.wanglib` returned 1, empty stdout, `E_ARCHIVE_DUPLICATE: repeated source module` for `deps/pkg0/main.wang`.

## Acceptance

- `openspec validate avoid-archive-dependency-path-collisions --strict` passed.
- `cargo test --locked --offline -j 2 -p wang-core --test archive_module_paths` passed on Foshan: 3 passed, 0 failed, 0 ignored. The bounded Job drained to zero and the existing CLI digest stayed unchanged. This group checks the same collision with a second file in the external package, both import orders, multiple packages and gaps, case and decimal near matches, repeat encoding, removal of all sources before rechecking, and normalized duplicate refusal.
- Integrated CLI expected: the same source and cold runs print `42` and return 0. Checked file order is `main.wang`, `deps/pkg1/main.wang`, `deps/pkg0/main.wang`; the link for `local_alias` must target `deps/pkg1/main.wang`. This expectation is not baseline evidence.

## Integrated Windows receipt

Tested c39730c652fbf5243a343b8c10c9ff32302d130d, CLI SHA-256 94490AB427386F0C1652A5DDA0E8B786F6C3EDFD76C47583F9ABB6A80E2BF85D. The three real CLI commands succeeded; source and cold stdout were each exactly 42, and no loose Wang source remained accessible during cold execution. ABI 2 header kept file order main.wang, deps/pkg1/main.wang, deps/pkg0/main.wang and the local_alias link pointed to deps/pkg1/main.wang. Three targeted Rust cases passed and the owned process group drained. No release, whole repository or cross-platform tests.
