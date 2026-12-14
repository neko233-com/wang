# Verification

NEKO233 Windows x64, local MSVC/Rust, checked detached base `b1a8004`. Windows self-link runtime was generated with the existing script, and Cargo used locked offline dependencies.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -p wang-core --test f4_hot_publication` | 4 passed |
| `cargo test --locked --offline --workspace --all-targets --quiet` | 957 passed, 0 failed; one pre-existing mutation campaign ignored |
| `pwsh -NoProfile -File tests/embed-dotnet-hot-reload.ps1` | Passed against the rebuilt Windows DLL; v1 state 11, successful hot reload 12, rejected generation leaves 13, ordinary cold load resets to 101 |
| `openspec validate guard-hot-publication-boundaries --strict --no-interactive` | Passed |
| `openspec validate hot-reload-modules --type spec --strict --no-interactive` | Passed |
| `git diff --cached --check` | Passed |

On unchanged code a real watcher publishing during a nested old call dropped its final output and update: `old-start / new-entry / 7 / 101 / 202`. A named host call returned `runtime error: hot reload requested` rather than its result. A candidate initializer dispatched a real worker before a deliberate failure; the installed program rolled back, but its retained shared marker was already 17 instead of 0.

After the fix the nested request finished (`old-start / old-finished / new-entry / 8 / 101 / 202`). The parked worker executed code with its old checked module indices (101), and new entry work used v2 (202) after actual index reordering. The named call returned 32 on v1 and left the watcher candidate queued until a restartable entry. Eighty rejected dispatch attempts through four worker entry shapes returned the stable diagnostic without changing the old marker, project, reload count or Arc references; the next successful generation dispatched normally. Cold initialization still admitted a real worker that returned a marker value of 42.

These are exact native Windows VM and desktop embedding probes, not a general ability to move live frames, roll back synchronous external effects, or hot-swap resumable continuations. No C or native plugin locking was changed.
