# Verification

NEKO233 Windows x64 with local MSVC Rust, offline Cargo and .NET SDK 11.0.100.

| Command | Result |
| --- | --- |
| `cargo build --locked --offline -p wang-cli -p wang-embed` | Passed; standalone C test linked the resulting import library/DLL |
| `cargo test --locked --offline -p wang-core -p wang-embed --all-targets --quiet` | 671 passed, 0 failed; previously ignored 100k-input mutation campaign remained ignored |
| `pwsh -NoProfile -File tests/embed-record-abi.ps1` | Passed; distinct Win64 C host processes |
| `pwsh -NoProfile -File tests/embed-dotnet-hot-reload.ps1` | Re-passed; same-engine hot state 11→12, rollback 13, explicit cold load 101 |
| `openspec validate portable-embed-records --strict --no-interactive` | Passed |
| `openspec validate portable-records --type spec --strict --no-interactive` | Passed |
| `git diff --cached --check` | Passed |

Separate writer processes emitted V1 and V2 data to files, then exited. Later independent DLL-loaded C processes accepted V1→V1, V1→V2 (class/field names changed, ID 2 retired), V2→V2, and rejected V2→V1, all writing only after explicit application. V1 matched a literal byte-for-byte golden. V3 could not read records missing its added field despite a hot default. Wrong type, truncation, unknown/duplicate IDs and same-version tombstones failed without replacing the cold globals or consuming a handle. Short output reported its size without writing any of the record payload. Rust tests covered all declared widths, signed zero, UTF-8/NUL, and changes to retired IDs across checked declarations.

This is real host ABI and cross-process wire validation on Windows only. It does not establish native-code serialization, an automatic storage/migration engine, Unity, Android/iOS/Web parity or BlackEngine consumption.
