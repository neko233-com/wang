# Verification

NEKO233 Windows x64, locally installed MSVC Rust with offline dependencies. The reproduction used one live VM. Before the change an erased bytes hot slot read as 97; a candidate initializer wrote 120 then failed intentionally. Although project identity and reload count rolled back, the still-serving old code then read 120. The first regression failed on exactly this assertion before modifying the interpreter.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f4_erased_reload --test hot_transactions --test hotswap --test wanglib_gate` | 20 passed (3 new, 6 existing transactions, 6 existing hotswap, 5 archive/policy) |
| `openspec validate reject-unsafe-erased-hot-state --strict --no-interactive` | Passed |
| `git diff --cached --check` | Passed |

After the change a replacement initializer mutates both erased supported values and panics; the original project still runs, reload_count stays unchanged, and old bytes/JSON contents remain 97 and 7. A successful swap keeps typed slots and multiple erased aliases, including nested fields, coherent while old host-held aliases see unmodified bytes/JSON. A nested erased object cannot be safely snapshotted, so E_HOT_SCHEMA_INCOMPATIBLE points to its field before the candidate emits any initialization output.

This is live in-process VM proof, not APK, iOS, Web, BlackEngine, opaque typed handle or external side-effect rollback.
