# Windows x64: explicit WNGR1 record routes

## Scope and inputs

The [focused commands](design.md#verification) ran locally on Windows x64 MSVC on 2026-12-15. The Rust source under test was `517a8461417b44d557b0689233bce4cea97e97a3` (tree `2964d3087602dd9a8a770c754594b7bcbc9b8476`, parent `dd847edf8e22c34d60187dda520ff6cd13eb949e`). A fresh target, private temporary directory and locked offline build with two jobs, dev/test debug info disabled and no Wang overrides were used.

Only `wang-core` and its dependencies were built. The package manifest and lock entry have no dependency on `wang-aot`, and the core depfile includes `record.rs` but no AOT runtime objects. No Windows Types or other runtime assets were copied or rebuilt. This is a Rust integration test, not a Wang application, CLI, native host or DLL run.

## Results

The single `f4_portable_records` invocation passed 10/10, with no ignored, failed or filtered tests (0.10 s in the test harness). Preflight collected the ten actual test names and the log matched all ten. Five existing tests covered declaration checks, tombstone syntax and history, hot-state separation and scalar round-trip. The five new cases covered:

- `chain_reencodes_then_fills_by_id_not_field_or_class_name`: compare versions 2, 3 and 4 to independently assembled little-endian records. The first transition reorders and renames fields, the next two fill new IDs. Retained values win over conflicting seeds; embedded NUL, UTF-8 and negative zero survive. The existing adjacent helper still rejects a rename-only step and an inexact writer.
- `chain_preserves_retired_wire_evidence_across_untyped_hops`: a bool ID passes through two untyped tombstones. A later bool pin succeeds; an int8 pin, unproven new pin, reuse, lost tombstone and malformed retired bool are rejected.
- `chain_refuses_invalid_steps_without_publishing_a_prefix`: reject skipped, repeated or decreasing versions, wrong modes, retained type changes, wrong schema/version, missing, malformed, unknown, duplicate, truncated or trailing seed data. A previously imported object keeps its value and a later valid call succeeds.
- `chain_enforces_route_version_and_intermediate_limits`: accept 32 steps, reject 0 and 33, reject advancing past the uint32 ceiling, accept a 1 MiB intermediate and reject a larger intermediate even if the final record could fit.
- `chain_preserves_maximum_count_in_numeric_order`: re-encode 1024 sparse IDs across reversed field declarations in canonical order, reject 1025 input fields.

The first strict change check exited 1 because the PR6 requirement summary exceeded 500 characters. The initial spec check was not started. In `0ff35978a4caf1aefa68b414326dd037594173b2` (tree `0e228e43539d63622a97354a227b67c4674a2458`) only the two matching specification files changed: the step-authorization sentence moved into a scenario. Both scoped strict checks then passed with no stderr. The tested code and tests are byte-identical; there was no second Cargo invocation.

| Parent command | PID | Deadline | Observed | Exit |
|---|---:|---:|---:|---:|
| Cargo `f4_portable_records` | 133064 | 720 s | 81.841 s | 0 |
| Initial strict change | 45760 | 30 s | 0.942 s | 1 |
| Revised strict change | 106016 | 30 s | 0.826 s | 0 |
| Revised strict spec | 6316 | 30 s | 0.655 s | 0 |

Each root was assigned to its own Job before execution. Both captured streams reached EOF and each Job had zero active members before cleanup. The revised change Job briefly reported one member at root exit and zero by EOF. The Cargo log also contains three existing dead-code warnings in `reflection.rs`.

## Measured SHA-256

| Artifact | Digest |
|---|---|
| `crates/wang-core/src/record.rs` | `FA89A5AD7E56693E81E088660DAD9906E8CCB5F1AED12E3CE4AF7D0467FE9354` |
| `crates/wang-core/tests/f4_portable_records.rs` | `ACF430268E9E48B17BC15356B921E4953D9E0A2DA923FC144204D36F17DCBD2B` |
| `f4_portable_records-bc6582ef87c78a31.exe` | `A07E44981FC0740672E0EB1F35DF1EB9F09C0027D9249E9A62BC0333FEDD79E7` |
| `libwang_core-23a887b8057c4a79.rlib` | `DB40C231F860B1DA584483EDDED1CA75B840C898E5D896738866D721613C72EF` |
| Cargo stdout | `1CBC21B9887AC3B33369AD1EE4825922AA08AF95FE88273B8280D48562B4E0DF` |
| Cargo stderr | `3044EDAC84EB59D04DB72DB689CCA6C096DF2B2CAE0A67CF9C19555A12C23EFD` |
| Initial strict warning (stderr) | `F9453A25AE1AD4886FEDDDA60E7345B2BE471A46BB2EB4CE06CD7BAB0140A4D7` |

The route accepts checked declarations supplied by its caller. This does not authenticate external histories, perform arbitrary type conversion or establish persistence, file rollback, deployment, other platforms or new C ABI behavior.
