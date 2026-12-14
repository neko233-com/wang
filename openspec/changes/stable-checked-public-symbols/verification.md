# Verification

NEKO233 Windows x64, local MSVC/Rust and offline cached Cargo dependencies.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -p wang-cli --test stable_symbols` | Three tests passed |
| `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force` | Rebuilt ignored self-link assets; an initial broad test had stale/incomplete assets and unresolved runtime symbols |
| `cargo test --locked --offline -p wang-core -p wang-cli --all-targets --quiet` | 805 passed, 0 failed after rebuilding; existing 100k-input mutation campaign ignored |
| `openspec validate stable-checked-public-symbols --strict --no-interactive` | Passed |
| `openspec validate stable-public-symbols --type spec --strict --no-interactive` | Passed |
| `git diff --cached --check` | Passed |

Two real checkout roots, public function rename, reordered imports and different aliases produced identical IDs. The root package and symbol SHA were pinned to independently computed length-prefixed golden values. The legacy JSON still exposed its project-local m0 key; a generated `.wanglib` was refused by the durable query. Querying source with an entry that panics did not execute it.

Three local Git cache fixtures reused the same display package name and namespace. Two versions and two commits at the same manifest version remained distinct. Missing cache, mismatched HEAD, dirty checked source, absent and ambiguous pins, unlocked path packages and a physical module with two package owners returned errors. Failure did not create the missing cache, reset HEAD or rewrite dirty source. Tests used a deliberately unresolvable fixture origin and did not contact a server.

Public source-only identity; no signature proof, archive metadata upgrade, C ABI compatibility or device signoff. Parser/editor grammars were not modified.
