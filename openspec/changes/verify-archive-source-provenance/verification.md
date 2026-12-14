# Verification

NEKO233 Windows x64, local MSVC/Rust, Cargo locked and offline.

| Command | Result |
| --- | --- |
| `cargo build --locked --offline -p wang-cli -p wang-embed` | Passed |
| `cargo test --locked --offline -p wang-core -p wang-cli -p wang-embed --all-targets --quiet` | 822 passed, 0 failed; one existing 100k-input mutation campaign ignored |
| `pwsh -NoProfile -File tests/embed-record-abi.ps1` | Passed against the rebuilt DLL, including ordinary archive loads and cross-process wire records |
| `pwsh -NoProfile -File tests/embed-dotnet-hot-reload.ps1` | Passed against the rebuilt DLL; compatible reload retained state, bad schema rolled back, cold load reset |
| `openspec validate verify-archive-source-provenance --strict --no-interactive` | Passed |
| `openspec validate archive-source-provenance --type spec --strict --no-interactive` | Passed |
| `git diff --cached --check` | Passed |

Real Git fixtures established exact locked package bytes and two different commits with the same manifest version/source text. Identical sources independently packed from different checkout directories produced identical bytes. The archive containing locked packages, aliased package links and an embedded library passed ordinary runtime decoding and independent verification against the mirror. Renaming a public declaration and reordering and re-aliasing imports did not change verified symbol IDs, although the actual archive digest changed.

A missing explicit authority, legacy archive with no claims, changed source alone or with recomputed hashes, changed runtime links/capabilities, duplicated files/links/claims and an alternate exact Git pin all failed. The provenance fixture contains a build hook and program entry that would panic if executed; packing and verification never executed them, and verified transport was checked from local re-generated inputs. Existing ordinary archive and host flows still passed.

This is an offline equality proof against the explicit authority, not a signature, device deployment or a guarantee that opted-in archive transport paths preserve active hot state when switching pack modes or Git pins.
