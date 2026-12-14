# Verification

NEKO233 Windows x64, local MSVC Rust, offline dependencies. No native ABI, archived format, language grammar, editor tokenization or editor adapter change. Core formatter and editor services ran in the core suite; individual editor plugin builds were not part of this slice.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -p wang-core --test f4_stable_field_ids --test hot_transactions --test hotswap --test f4_erased_reload --test wanglib_gate` | 25 passed (4 new, 21 existing) |
| `cargo test --locked --offline -p wang-core --all-targets` | 653 passed, 0 failed; the pre-existing 100,000-input `mutation_campaign` remained ignored |
| `openspec validate stable-hot-field-ids --strict --no-interactive` | Passed |
| `openspec validate hot-reload-modules --type spec --strict --no-interactive` | Passed |
| `git diff --cached --check` | Passed |

One live VM loaded two distinct rechecked `.wanglib` archives: a mutated ID-1 value survived renaming and reordering; a new ID reusing the old field spelling received its own default. The candidate kept class/bytes/JSON aliases without writing old host-held objects. The retired ID was dropped, another same-version reorder succeeded, and a separately injected initialization failure left the old state installed. Incompatible generations could not run even a logging candidate initializer when there were no live instances. Ordinary compiler checking covered malformed annotations and unsupported field layouts.

Only same-process VM behavior was verified. This does not validate real BlackEngine, APK/iOS/Web runtime consumers, native code hot replacement, persisted-state compatibility, or rollback of external effects.
